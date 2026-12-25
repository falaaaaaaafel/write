//! Draws what is in the text without being seen, for those who want to see it: a dot for a space, an
//! arrow for a tab, and names for the breaks.
use crate::{
    paint::{View, ink, stroke, trace},
    theme::{contrast, on_page, page_color},
};
use gpui::{
    App, Bounds, Corners, Hsla, PathBuilder, SharedString, TextAlign, TextRun, Window, fill, font, point, px, size,
    transparent_black,
};
use write_doc::format::{LineStyle, Rgb};
use write_layout::{
    Rect, Start,
    line::{ParaBox, Sign},
    object::Step,
};

/// Below this size, in pixels, signs would only be dirt between the words.
const LEAST: f32 = 5.0;

/// What a section that begins like this has before it.
fn break_name(s: Start) -> &'static str {
    match s {
        Start::NextPage => "Section Break (Next Page)",
        Start::Continuous => "Section Break (Continuous)",
        Start::NextColumn => "Section Break (Next Column)",
        Start::EvenPage => "Section Break (Even Page)",
        Start::OddPage => "Section Break (Odd Page)",
    }
}

/// Draws the signs of line `n` of a paragraph that stands at a place on the page.
pub fn show(v: &View, para: &ParaBox, n: usize, (x, y): (f32, f32), ground: Option<Rgb>, w: &mut Window, cx: &mut App) {
    let line = &para.lines[n];
    let area = Rect::new(x - 40.0, y, para.width + 80.0, line.height);
    if line.height * v.scale < LEAST || !v.rect(area).intersects(&v.clip) {
        return;
    }
    // Blue as everything that is about writing, unless that would not show here.
    let below = ground.map_or(on_page().paper, page_color);
    let accent = on_page().accent;
    let ink = if contrast(accent, below) >= 3.0 { accent } else { ink(None, ground) }.opacity(0.75);
    let back = para.format.bidi;
    let base = y + line.base;
    let ends = para.format.right.max(0.0);
    let edge = if back { x + ends } else { x + para.width - ends };
    let mut from = None;
    for s in para.signs(n) {
        let (a, z, mid) = (x + s.from, x + s.to, x + (s.from + s.to) / 2.0);
        let up = |part: f32| base - part * s.size;
        match s.sign {
            Sign::Space => dot(v, (mid, up(0.27)), s.size * 0.065, true, ink, w),
            Sign::FixedSpace => dot(v, (mid, up(0.55)), s.size * 0.11, false, ink, w),
            Sign::Tab => {
                let long = ((z - a) * 0.8).min(s.size * 1.2) * if back { -1.0 } else { 1.0 };
                arrow(v, (mid - long / 2.0, up(0.27)), (mid + long / 2.0, up(0.27)), s.size, ink, w);
            }
            // At the end of a line it is a hyphen that shows anyway.
            Sign::Hyphen if z - a > 0.01 => {}
            // It has no room of its own between the letters, so it stands below them.
            Sign::Hyphen => letter(v, "¬", (mid, base + 0.36 * s.size), 0.8 * s.size, ink, w, cx),
            Sign::LineBreak => {
                let way = if back { -1.0 } else { 1.0 };
                let (far, near) = (a + way * s.size * 0.75, a + way * s.size * 0.1);
                let steps = [Step::Move(far, up(0.6)), Step::Line(far, up(0.27))];
                draw(v, &steps, s.size, ink, w);
                arrow(v, (far, up(0.27)), (near, up(0.27)), s.size, ink, w);
            }
            Sign::PageBreak | Sign::ColumnBreak => {
                let name = if s.sign == Sign::PageBreak { "Page Break" } else { "Column Break" };
                // The end of the paragraph stands behind the line, as it does in the text.
                let room = s.size * if back { -0.8 } else { 0.8 };
                named(v, name, (a, edge - room), up(0.27), (s.size, ink), w, cx);
                from = Some(edge - room);
            }
            Sign::Mark => flag(v, (a, up(0.0)), s.size, back, ink, w),
            Sign::Paragraph => {
                let at = from.take().unwrap_or(a);
                let wide = s.size * if back { -0.75 } else { 0.75 };
                letter(v, "¶", (at + wide / 2.0, base), s.size, ink, w, cx);
                let sections = &v.layout.sections;
                let ends = sections.iter().position(|s| s.id == para.para.id).and_then(|n| sections.get(n + 1));
                if let Some(next) = ends {
                    named(v, break_name(next.start), (at + wide * 1.2, edge), up(0.27), (s.size, ink), w, cx);
                }
            }
        }
    }
}

fn dot(v: &View, (x, y): (f32, f32), r: f32, full: bool, ink: Hsla, w: &mut Window) {
    // One thinner than a pixel would come and go while the page is scrolled.
    let r = v.len(r).max(px(0.6));
    let b = Bounds::centered_at(v.at(x, y), size(r * 2.0, r * 2.0));
    let mut q = fill(b, if full { ink } else { transparent_black() });
    q.corner_radii = Corners::all(r);
    if !full {
        q.border_widths = gpui::Edges::all((r / 2.5).max(px(0.7)));
        q.border_color = ink;
    }
    w.paint_quad(q);
}

fn draw(v: &View, steps: &[Step], letters: f32, ink: Hsla, w: &mut Window) {
    let wide = v.len(letters * 0.06).max(px(0.8));
    if let Some(p) = trace(steps, PathBuilder::stroke(wide), |x, y| v.at(x, y)) {
        w.paint_path(p, ink);
    }
}

fn arrow(v: &View, from: (f32, f32), to: (f32, f32), letters: f32, ink: Hsla, w: &mut Window) {
    draw(v, &[Step::Move(from.0, from.1), Step::Line(to.0, to.1)], letters, ink, w);
    // The head is never longer than the arrow.
    let head = (letters * 0.18).min((to.0 - from.0).abs()) * (to.0 - from.0).signum();
    let far = head.abs();
    let steps = [Step::Move(to.0 - head, to.1 - far), Step::Line(to.0, to.1), Step::Line(to.0 - head, to.1 + far)];
    draw(v, &steps, letters, ink, w);
}

/// A small flag that stands between two letters and flies above them.
fn flag(v: &View, (x, foot): (f32, f32), letters: f32, back: bool, ink: Hsla, w: &mut Window) {
    let (top, high) = (foot - 1.12 * letters, 0.3 * letters);
    let far = x + letters * if back { -0.42 } else { 0.42 };
    draw(v, &[Step::Move(x, foot), Step::Line(x, top)], letters, ink, w);
    let cloth = [Step::Move(x, top), Step::Line(far, top + high / 2.0), Step::Line(x, top + high), Step::Close];
    if let Some(p) = trace(&cloth, PathBuilder::fill(), |x, y| v.at(x, y)) {
        w.paint_path(p, ink);
    }
}

/// Text in the font of the window.
fn shaped(text: &'static str, size: f32, v: &View, ink: Hsla, w: &Window) -> gpui::ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font(crate::kit::FONT),
        color: ink,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    w.text_system().shape_line(SharedString::from(text), v.len(size), &[run], None)
}

/// A sign that is a letter, with its middle here and its foot on the line.
fn letter(v: &View, text: &'static str, (x, base): (f32, f32), size: f32, ink: Hsla, w: &mut Window, cx: &mut App) {
    let line = shaped(text, size * 0.92, v, ink, w);
    let at = v.at(x, base) - point(line.width() / 2.0, line.ascent);
    let _ = line.paint(at, line.ascent + line.descent, TextAlign::Left, None, w, cx);
}

/// A dotted line from one place to another, at this height, with a name in its middle. It is as large as the
/// letters next to it.
fn named(
    v: &View,
    name: &'static str,
    (a, z): (f32, f32),
    y: f32,
    (size, ink): (f32, Hsla),
    w: &mut Window,
    cx: &mut App,
) {
    let (a, z) = (v.at(a.min(z), y), v.at(a.max(z), y));
    let room = z.x - a.x;
    let thin = px(1.0);
    let line = shaped(name, size.clamp(7.0, 9.0), v, ink, w);
    let gap = px(6.0);
    let text = line.width() + gap * 2.0;
    if text + gap * 4.0 > room {
        // Without room for both, the line alone says that something ends here.
        return stroke(a, z.max(&a), thin, LineStyle::Dotted, ink, w);
    }
    let (left, right) = (a.x + (room - text) / 2.0, a.x + (room + text) / 2.0);
    stroke(a, point(left, a.y), thin, LineStyle::Dotted, ink, w);
    stroke(point(right, a.y), z, thin, LineStyle::Dotted, ink, w);
    let high = line.ascent + line.descent;
    let _ = line.paint(point(left + gap, a.y - high * 0.56), high, TextAlign::Left, None, w, cx);
}
