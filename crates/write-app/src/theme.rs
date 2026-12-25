//! Colours of the window: frosted islands on a ground that takes the colour of the section, one blue
//! for what is chosen, and a few colours that tell kinds of commands apart. All of it is there twice, for
//! a bright window and for a dark one.
use crate::{
    night::{NIGHT, night},
    size,
};
use gpui::{Background, BoxShadow, Hsla, Rgba, linear_color_stop, linear_gradient, px};
use std::{cell::Cell, sync::LazyLock};
use write_doc::format::Rgb;

/// A colour by lightness (0 to 1), chroma and hue in degrees, which keeps equal steps looking equal.
pub fn oklch(l: f32, c: f32, h: f32) -> Hsla {
    let [r, g, b] = from_oklab([l, c * h.to_radians().cos(), c * h.to_radians().sin()]).map(|v| v.clamp(0.0, 1.0));
    Rgba { r, g, b, a: 1.0 }.into()
}

/// Red, green and blue of a colour that is given by its lightness, how red instead of green it is, and
/// how yellow instead of blue. Some are more than a screen can show, which makes them larger than 1 or
/// smaller than 0.
pub(crate) fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let cube = |v: f32| v * v * v;
    let (x, y, z) = (
        cube(l + 0.396_337_78 * a + 0.215_803_76 * b),
        cube(l - 0.105_561_346 * a - 0.063_854_17 * b),
        cube(l - 0.089_484_18 * a - 1.291_485_5 * b),
    );
    let encode = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
        -0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
    .map(encode)
}

/// The other way round.
pub(crate) fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(linear);
    let (x, y, z) = (
        (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt(),
        (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt(),
        (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt(),
    );
    [
        0.210_454_26 * x + 0.793_617_8 * y - 0.004_072_047 * z,
        1.977_998_5 * x - 2.428_592_2 * y + 0.450_593_7 * z,
        0.025_904_037 * x + 0.782_771_77 * y - 0.808_675_77 * z,
    ]
}

/// How much light a part of a colour gives.
fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// How much light a colour gives, from 0 for black to 1 for white.
pub(crate) fn brightness(c: [f32; 3]) -> f32 {
    let [r, g, b] = c.map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn color(c: Rgb) -> Hsla {
    Rgba { r: f32::from(c.0) / 255.0, g: f32::from(c.1) / 255.0, b: f32::from(c.2) / 255.0, a: 1.0 }.into()
}

/// Colours of a section: a strong one, a soft surface, text on that surface, and the ground of the window.
pub struct Tint {
    pub strong: Hsla,
    pub soft: Hsla,
    pub text: Hsla,
    pub ground: Hsla,
}

pub struct Theme {
    pub dark: bool,
    /// A page of a document.
    pub paper: Hsla,
    /// The ground of the window, away from the corner that has the colour of the section.
    pub back: Hsla,
    /// What lies on the ground and lets a little of it through.
    pub glass: Hsla,
    /// The bright edge of glass.
    pub glint: Hsla,
    /// The ground of a dialog, on which its cards lie.
    pub sheet: Hsla,
    pub surface: Hsla,
    /// Boxes, plain buttons and other controls that can be recognized without a frame.
    pub fill: Hsla,
    pub text: Hsla,
    pub quiet: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub edge: Hsla,
    /// The frame of a box that may be empty, and of a switch that is off.
    pub box_edge: Hsla,
    /// Lines, signs and words about what is chosen or being done.
    pub accent: Hsla,
    /// The ground of the button for what one came for.
    pub main: Hsla,
    pub main_hover: Hsla,
    pub hover: Hsla,
    pub press: Hsla,
    pub chosen: Hsla,
    pub chosen_edge: Hsla,
    /// Words and signs on the main button, on tiles and on other strong colours.
    pub on_accent: Hsla,
    /// A label that floats over the pages, and what is written on it.
    pub chip: Hsla,
    pub on_chip: Hsla,
    /// What slides below the choice that holds.
    pub thumb: Hsla,
    /// The edge of a little field of colour.
    pub rim: Hsla,
    pub blue: Hsla,
    pub green: Hsla,
    pub amber: Hsla,
    pub rose: Hsla,
    pub violet: Hsla,
    /// The colour of all shadows.
    pub shade: Hsla,
    /// Over what a dialog leaves behind.
    pub veil: Hsla,
    /// Over what is selected: the first of these that shows on what is below.
    pub select: [Hsla; 3],
    /// Behind text that was looked for, and behind the place that is gone to.
    pub found: Hsla,
    pub found_now: Hsla,
    pub danger: Hsla,
    /// Sections take these in turn.
    pub tints: [Tint; 3],
}

impl Theme {
    pub fn section(&self, n: usize) -> &Tint {
        &self.tints[n % self.tints.len()]
    }
}

/// Greys that let what is behind them through look right on glass, on cards and on tints alike.
fn grey(a: f32) -> Hsla {
    oklch(0.565, 0.017, 286.0).opacity(a)
}

static LIGHT: LazyLock<Theme> = LazyLock::new(|| Theme {
    dark: false,
    paper: gpui::white(),
    back: oklch(0.945, 0.013, 262.0),
    glass: gpui::white().opacity(0.88),
    glint: gpui::white().opacity(0.9),
    sheet: oklch(0.963, 0.007, 286.0),
    surface: gpui::white(),
    fill: grey(0.13),
    text: oklch(0.227, 0.004, 286.0),
    quiet: oklch(0.45, 0.01, 286.0),
    faint: oklch(0.5, 0.01, 286.0),
    line: grey(0.22),
    edge: oklch(0.86, 0.008, 286.0),
    box_edge: oklch(0.63, 0.01, 286.0),
    accent: oklch(0.507, 0.18, 257.0),
    main: oklch(0.507, 0.18, 257.0),
    main_hover: oklch(0.455, 0.165, 257.0),
    hover: grey(0.1),
    press: grey(0.24),
    chosen: oklch(0.603, 0.218, 257.0).opacity(0.14),
    chosen_edge: oklch(0.603, 0.218, 257.0),
    on_accent: gpui::white(),
    chip: oklch(0.227, 0.004, 286.0),
    on_chip: gpui::white(),
    thumb: gpui::white(),
    rim: oklch(0.3, 0.04, 262.0).opacity(0.18),
    blue: oklch(0.563, 0.2, 257.5),
    green: oklch(0.58, 0.155, 149.0),
    amber: oklch(0.615, 0.15, 57.0),
    rose: oklch(0.59, 0.21, 16.0),
    violet: oklch(0.565, 0.21, 304.0),
    shade: oklch(0.3, 0.04, 262.0),
    veil: oklch(0.3, 0.04, 262.0).opacity(0.24),
    select: [oklch(0.603, 0.218, 257.0), oklch(0.324, 0.152, 262.0), oklch(1.0, 0.0, 0.0)].map(|c| c.opacity(0.26)),
    found: oklch(0.86, 0.16, 88.0).opacity(0.5),
    found_now: oklch(0.8, 0.17, 68.0),
    danger: oklch(0.52, 0.195, 28.0),
    tints: [
        Tint {
            strong: oklch(0.563, 0.2, 257.5),
            soft: oklch(0.948, 0.025, 255.0),
            text: oklch(0.411, 0.112, 256.0),
            ground: oklch(0.915, 0.035, 255.0),
        },
        Tint {
            strong: oklch(0.58, 0.155, 149.0),
            soft: oklch(0.947, 0.036, 153.0),
            text: oklch(0.42, 0.105, 149.0),
            ground: oklch(0.935, 0.04, 154.0),
        },
        Tint {
            strong: oklch(0.615, 0.15, 57.0),
            soft: oklch(0.954, 0.039, 77.0),
            text: oklch(0.445, 0.105, 60.0),
            ground: oklch(0.94, 0.045, 72.0),
        },
    ],
});

/// What is nearer is brighter here, as shadows hardly show on a dark ground.
static DARK: LazyLock<Theme> = LazyLock::new(|| Theme {
    dark: true,
    paper: color(NIGHT),
    back: oklch(0.155, 0.008, 270.0),
    glass: oklch(0.275, 0.009, 270.0).opacity(0.9),
    glint: gpui::white().opacity(0.09),
    sheet: oklch(0.225, 0.007, 280.0),
    surface: oklch(0.29, 0.009, 280.0),
    fill: grey(0.26),
    text: oklch(0.965, 0.003, 286.0),
    quiet: oklch(0.8, 0.01, 286.0),
    faint: oklch(0.765, 0.01, 286.0),
    line: grey(0.42),
    edge: oklch(0.45, 0.01, 286.0),
    box_edge: oklch(0.62, 0.012, 286.0),
    accent: oklch(0.775, 0.125, 253.0),
    main: oklch(0.53, 0.185, 257.0),
    main_hover: oklch(0.475, 0.17, 257.0),
    hover: grey(0.2),
    press: grey(0.36),
    chosen: oklch(0.62, 0.19, 257.0).opacity(0.3),
    chosen_edge: oklch(0.68, 0.165, 255.0),
    on_accent: gpui::white(),
    chip: oklch(0.93, 0.004, 286.0),
    on_chip: oklch(0.2, 0.004, 286.0),
    thumb: oklch(0.47, 0.012, 280.0),
    rim: gpui::white().opacity(0.28),
    blue: oklch(0.645, 0.175, 256.0),
    green: oklch(0.64, 0.16, 149.0),
    amber: oklch(0.655, 0.145, 60.0),
    rose: oklch(0.66, 0.2, 16.0),
    violet: oklch(0.65, 0.19, 304.0),
    shade: gpui::black(),
    veil: gpui::black().opacity(0.5),
    select: [
        oklch(0.65, 0.18, 256.0).opacity(0.38),
        oklch(0.324, 0.152, 262.0).opacity(0.3),
        gpui::white().opacity(0.26),
    ],
    found: oklch(0.58, 0.115, 88.0).opacity(0.6),
    found_now: oklch(0.54, 0.125, 60.0),
    danger: oklch(0.745, 0.15, 24.0),
    tints: [
        Tint {
            strong: oklch(0.645, 0.175, 256.0),
            soft: oklch(0.325, 0.055, 257.0),
            text: oklch(0.86, 0.07, 254.0),
            ground: oklch(0.25, 0.06, 259.0),
        },
        Tint {
            strong: oklch(0.64, 0.16, 149.0),
            soft: oklch(0.32, 0.05, 152.0),
            text: oklch(0.87, 0.08, 152.0),
            ground: oklch(0.24, 0.045, 156.0),
        },
        Tint {
            strong: oklch(0.655, 0.145, 60.0),
            soft: oklch(0.325, 0.05, 66.0),
            text: oklch(0.875, 0.075, 74.0),
            ground: oklch(0.245, 0.042, 62.0),
        },
    ],
});

thread_local! {
    /// Whether the window is dark, and whether its pages are dark too. All windows look the same.
    static NOW: Cell<(bool, bool)> = const { Cell::new((false, false)) };
}

/// Makes the windows dark or bright from now on, and the pages in them.
pub fn darken(window: bool, pages: bool) {
    NOW.set((window, window && pages));
}

/// The colours of a dark window or a bright one, whatever this one is.
pub fn theme_of(dark: bool) -> &'static Theme {
    if dark { &DARK } else { &LIGHT }
}

pub fn theme() -> &'static Theme {
    theme_of(NOW.get().0)
}

/// The colours for what is drawn on the pages, which can be white in a dark window.
pub fn on_page() -> &'static Theme {
    theme_of(NOW.get().1)
}

/// A colour of a document as it shows in the window, such as in the name of a style.
pub fn window_color(c: Rgb) -> Hsla {
    color(if NOW.get().0 { night(c) } else { c })
}

/// A colour of a document as it shows on the pages.
pub fn page_color(c: Rgb) -> Hsla {
    color(page_rgb(c))
}

pub fn page_rgb(c: Rgb) -> Rgb {
    if NOW.get().1 { night(c) } else { c }
}

/// A colour between two others.
pub fn between(a: Hsla, b: Hsla, part: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (a.into(), b.into());
    let mix = |a: f32, b: f32| a + (b - a) * part;
    Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) }.into()
}

/// The ground of the window: the colour of a section in one corner, which fades towards the other.
pub fn ground(tint: Hsla, t: &Theme) -> Background {
    linear_gradient(160.0, linear_color_stop(tint, 0.0), linear_color_stop(t.back, 0.6))
}

/// A colour that is dark enough for white signs, so that they stand out this much.
fn below_white(tone: Hsla, least: f32) -> Hsla {
    let mut steps = (0..20).map(|n| between(tone, gpui::black(), n as f32 * 0.05));
    steps.find(|c| contrast(gpui::white(), *c) >= least).unwrap_or(gpui::black())
}

/// The same colour as a ground for white words.
pub fn deep(tone: Hsla) -> Hsla {
    below_white(tone, 4.5)
}

/// The two ends of the colour of a tile, on which a white sign stands.
fn ends(tone: Hsla) -> [Hsla; 2] {
    if theme().dark {
        // Signs without a tile are bright, for the dark that they stand on. A tile has to be darker.
        return [3.3, 4.2].map(|least| below_white(tone, least));
    }
    [between(tone, gpui::white(), 0.1), between(tone, gpui::black(), 0.09)]
}

pub fn tile_ground(tone: Hsla) -> Background {
    let [top, bottom] = ends(tone);
    linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(bottom, 1.0))
}

/// The shadow under an island on the ground of the window.
pub fn raised() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(size::px(0.), size::px(1.), c.opacity(0.07)).blur_radius(size::px(2.)),
        BoxShadow::new(size::px(0.), size::px(4.), c.opacity(0.11))
            .blur_radius(size::px(14.))
            .spread_radius(size::px(-5.)),
    ]
}

/// The shadow under something small that can be slid or pressed.
pub fn knob() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(size::px(0.), size::px(0.), c.opacity(0.08)).spread_radius(size::px(0.5)),
        BoxShadow::new(size::px(0.), size::px(1.5), c.opacity(0.22)).blur_radius(size::px(4.)),
    ]
}

/// The shadow under a sheet of paper.
pub fn paper() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(px(0.), px(1.), c.opacity(0.1)).blur_radius(px(3.)),
        BoxShadow::new(px(0.), px(20.), c.opacity(0.17)).blur_radius(px(30.)).spread_radius(px(-18.)),
    ]
}

/// The shadow under menus and tips, which float above everything.
pub fn floating() -> Vec<BoxShadow> {
    let c = theme().shade;
    vec![
        BoxShadow::new(size::px(0.), size::px(0.), c.opacity(0.1)).spread_radius(size::px(1.)),
        BoxShadow::new(size::px(0.), size::px(14.), c.opacity(0.26))
            .blur_radius(size::px(40.))
            .spread_radius(size::px(-8.)),
    ]
}

/// How well two colours can be told apart, from 1 for the same ones to 21 for black and white.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let light = |c: Hsla| {
        let c: Rgba = c.into();
        brightness([c.r, c.g, c.b])
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

/// What one sees of a colour that lets some of the one below it through.
pub fn on(top: Hsla, below: Hsla) -> Hsla {
    between(below, Hsla { a: 1.0, ..top }, top.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_comes_back_from_oklab() {
        for c in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.5, 0.1], [0.05, 0.3, 0.9]] {
            let back = from_oklab(oklab(c));
            assert!(c.iter().zip(back).all(|(a, b)| (a - b).abs() < 0.002), "{c:?} became {back:?}");
        }
    }

    #[test]
    fn oklch_matches_the_browser() {
        // What a browser makes of oklch(.49 .2 264).
        let c: Rgba = oklch(0.49, 0.2, 264.0).into();
        let bytes = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
        for (a, b) in bytes.iter().zip([33, 82, 206]) {
            assert!((a - b).abs() <= 3, "{bytes:?}");
        }
    }

    /// Text must keep a contrast of 4.5 to 1 with what is behind it, and signs one of 3 to 1.
    #[test]
    fn text_can_be_read() {
        for dark in [false, true] {
            darken(dark, dark);
            legible(theme());
        }
        darken(false, false);
    }

    fn legible(t: &Theme) {
        let of = if t.dark { "dark" } else { "bright" };
        let grounds = [t.tints[0].ground, t.tints[1].ground, t.tints[2].ground, t.back];
        let glass = grounds.map(|g| on(t.glass, g));
        let cards = [t.surface, t.sheet];
        let (mut texts, mut signs) =
            (vec![(t.on_accent, t.main), (t.on_accent, t.main_hover), (t.on_chip, t.chip)], vec![]);
        for g in grounds {
            texts.extend([(t.text, g), (t.quiet, g), (t.faint, g)]);
            texts.extend([(t.text, on(t.fill, g)), (t.quiet, on(t.fill, g))]);
        }
        for g in glass.into_iter().chain(cards) {
            texts.extend([t.text, t.quiet, t.faint, t.accent, t.danger].map(|c| (c, g)));
            texts.extend([t.text, t.quiet].map(|c| (c, on(t.press, g))));
            texts.extend([t.text, t.quiet, t.accent].map(|c| (c, on(t.chosen, g))));
            texts.extend([t.text, t.quiet, t.faint].map(|c| (c, on(t.fill, g))));
            signs.extend([t.blue, t.green, t.amber, t.rose, t.violet, t.box_edge, t.chosen_edge].map(|c| (c, g)));
            signs.extend([t.blue, t.green, t.amber, t.rose, t.violet].map(|c| (c, on(t.hover, g))));
        }
        // Letters on the pages, also those that were looked for.
        for g in [t.paper, on(t.found, t.paper), t.found_now, on(t.select[0], t.paper)] {
            texts.push((page_color(Rgb(0, 0, 0)), g));
        }
        signs.extend([t.accent, t.rose, t.danger, t.chosen_edge].map(|c| (c, t.paper)));
        signs.push((t.text, t.thumb));
        for tint in &t.tints {
            signs.push((tint.strong, t.paper));
            texts.push((tint.text, tint.soft));
            texts.push((t.accent, tint.soft));
            signs.push((t.chosen_edge, tint.soft));
            signs.push((t.on_accent, tint.strong));
        }
        for tone in [t.blue, t.green, t.amber, t.rose, t.violet, t.quiet, t.danger] {
            signs.extend(ends(tone).map(|c| (t.on_accent, c)));
        }
        for (pairs, least) in [(texts, 4.5), (signs, 3.0)] {
            for (i, (a, b)) in pairs.into_iter().enumerate() {
                let (a_, b_): (Rgba, Rgba) = (a.into(), b.into());
                assert!(contrast(a, b) >= least, "{of}, pair {i} of {least}: {} for {a_:?} on {b_:?}", contrast(a, b));
            }
        }
    }
}
