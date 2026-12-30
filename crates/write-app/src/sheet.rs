//! Small pictures of pages: their paper and margins, the columns of the text and the lines around it.
use crate::{
    paint::{hair, stroke},
    size::{px, usual},
    theme::{on_page, page_color, theme},
};
use gpui::{AnyElement, Bounds, Pixels, Window, canvas, div, fill, point, prelude::*, size};
use write_doc::{
    Binding,
    format::{Align, Border, Edges, LineStyle, VAlign},
};
use write_layout::section::Section;

/// The paper of pictures that are not about a page of the document.
pub const A4: (f32, f32) = (595.3, 841.9);

/// A page as a small picture.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub size: (f32, f32),
    pub margins: Edges<f32>,
    pub gutter: f32,
    pub binding: Binding,
    /// The first column is on the right, and text begins there.
    pub from_right: bool,
    /// The width of each column and the space after it. Without any, there is one as wide as the page.
    pub columns: Vec<(f32, f32)>,
    /// A line between the columns.
    pub rule: bool,
    /// Where text is that does not fill the page. Without it, it does.
    pub spot: Option<VAlign>,
    /// Lines around the page, and whether they are measured from the text.
    pub lines: Edges<Option<Border>>,
    pub from_text: bool,
    /// A page number: at the bottom or the top, and on which side.
    pub number: Option<(bool, Align)>,
    pub notes: Option<NoteSheet>,
}

/// Notes on such a page.
#[derive(Clone, Copy, Debug)]
pub struct NoteSheet {
    /// How many columns they are in.
    pub columns: usize,
    /// How much of the width the line above them takes.
    pub line: f32,
    /// They are at the bottom of the page and not right below the text.
    pub low: bool,
}

impl Sheet {
    pub fn new(size: (f32, f32), margins: Edges<f32>) -> Sheet {
        Sheet {
            size,
            margins,
            gutter: 0.0,
            binding: Binding::Left,
            from_right: false,
            columns: vec![],
            rule: false,
            spot: None,
            lines: Edges::default(),
            from_text: false,
            number: None,
            notes: None,
        }
    }

    /// A page with margins as most have them.
    pub fn plain() -> Sheet {
        Sheet::new(A4, Edges { top: 72.0, bottom: 72.0, left: 72.0, right: 72.0 })
    }

    /// The first page of a section.
    pub fn of(s: &Section) -> Sheet {
        Sheet {
            gutter: s.gutter,
            binding: s.binding,
            from_right: s.bidi,
            columns: s.columns.clone(),
            rule: s.rule,
            spot: Some(s.valign).filter(|v| *v != VAlign::Top),
            lines: s.borders.lines,
            from_text: s.borders.from_text,
            ..Sheet::new(s.size, s.margins)
        }
    }

    /// The page that this one faces in a book.
    pub fn mirrored(self) -> Sheet {
        Sheet { margins: self.margins.mirrored(), binding: self.binding.mirrored(), ..self }
    }

    /// Draws the page as large as there is room for.
    pub fn draw(&self, b: Bounds<Pixels>, w: &mut Window) {
        let t = on_page();
        let k = (usual(b.size.width) / self.size.0).min(usual(b.size.height) / self.size.1);
        let (wide, high) = (self.size.0 * k, self.size.1 * k);
        let corner = b.center() - point(px(wide / 2.0), px(high / 2.0));
        let at = |x: f32, y: f32| corner + point(px(x * k), px(y * k));
        let area = |x: f32, y: f32, w: f32, h: f32| Bounds::new(at(x, y), size(px(w * k), px(h * k)));
        let sheet = area(0.0, 0.0, self.size.0, self.size.1);
        w.paint_quad(fill(sheet, t.box_edge).corner_radii(px(3.0)));
        w.paint_quad(fill(sheet.inset(px(1.0)), t.paper).corner_radii(px(2.0)));
        let m = self.margins;
        let (mut left, mut top, mut right) = (m.left, m.top.abs(), m.right);
        if self.gutter > 0.0 {
            let one = 1.0 / k;
            let (binding, side) = match self.binding {
                Binding::Left => (area(one, one, self.gutter, self.size.1 - 2.0 * one), &mut left),
                Binding::Right => {
                    let from = self.size.0 - one - self.gutter;
                    (area(from, one, self.gutter, self.size.1 - 2.0 * one), &mut right)
                }
                Binding::Top => (area(one, one, self.size.0 - 2.0 * one, self.gutter), &mut top),
            };
            w.paint_quad(fill(binding, t.chosen));
            *side += self.gutter;
        }
        let (inner, tall) = (self.size.0 - left - right, self.size.1 - top - m.bottom.abs());
        if inner <= 0.0 || tall <= 0.0 {
            return;
        }
        let body = area(left, top, inner, tall);
        let own = [(inner, 0.0)];
        let columns = if self.columns.is_empty() { &own[..] } else { &self.columns };
        let mut before = 0.0;
        for (n, (column, space)) in columns.iter().enumerate() {
            let last = n + 1 == columns.len();
            // Where something so wide is that begins so far from the side where the text does.
            let place = |from: f32, wide: f32| left + if self.from_right { inner - from - wide } else { from };
            let part = area(place(before, *column), top, *column, tall);
            w.paint_quad(fill(part, t.accent.opacity(0.07)));
            self.text(part, usual(b.size.height), n * 2, w);
            if self.rule && !last {
                let line = area(place(before + column + space / 2.0, 0.0), top, 0.0, tall);
                w.paint_quad(fill(line.dilate(px(0.5)), t.accent));
            }
            before += column + space;
        }
        if let Some(n) = self.notes {
            n.draw(body, self.from_right, w);
        }
        self.draw_lines(sheet, body, k, w);
        if let Some((bottom, align)) = self.number {
            let long = body.size.width * 0.16;
            let x = match align {
                Align::Center => (body.size.width - long) / 2.0,
                Align::Right => body.size.width - long,
                _ => px(0.0),
            };
            let bar = (usual(b.size.height) / 60.0).clamp(1.2, 3.5);
            let thick = px(bar * 2.2);
            let y = if bottom {
                (body.bottom() + sheet.bottom() - thick) / 2.0
            } else {
                (sheet.top() + body.top() - thick) / 2.0
            };
            let mark = Bounds::new(point(body.left() + x, y), size(long, thick));
            w.paint_quad(fill(mark, t.rose).corner_radii(px(2.0)));
        }
    }

    /// Text as bars: a paragraph of four lines, and then another one.
    fn text(&self, b: Bounds<Pixels>, all: f32, first: usize, w: &mut Window) {
        let high = usual(b.size.height);
        let (bar, pitch) = ((all / 60.0).clamp(1.2, 3.5), (high / 13.0).clamp(3.0, 14.0));
        let lines = (0..).map(|i| (i + first) % 4).scan(0.0, |y: &mut f32, i| {
            let at = *y;
            *y += if i == 3 { pitch * 1.5 } else { pitch };
            Some((at, i))
        });
        let room = match self.notes {
            Some(n) => high * (n.top() - 0.04),
            None if self.spot.is_some() => high * 0.45,
            None => high - pitch * 0.4,
        };
        let lines: Vec<_> = lines.take_while(|(y, _)| y + bar <= room).collect();
        let taken = lines.last().map_or(0.0, |(y, _)| y + bar);
        let from = match self.spot {
            Some(VAlign::Center) => (high - taken) / 2.0,
            Some(VAlign::Bottom) => high - taken,
            _ => pitch * 0.4,
        };
        for (y, i) in lines {
            let long = b.size.width * [0.98, 0.94, 1.0, 0.55][i];
            let x = if self.from_right { b.size.width - long } else { px(0.0) };
            let line = Bounds::new(b.origin + point(x, px(from + y)), size(long, px(bar)));
            w.paint_quad(fill(line, on_page().accent.opacity(0.45)).corner_radii(px(bar / 2.0)));
        }
    }

    /// The lines around the page. In a large picture two of them stand for a double one.
    fn draw_lines(&self, sheet: Bounds<Pixels>, body: Bounds<Pixels>, k: f32, w: &mut Window) {
        let l = &self.lines;
        let large = sheet.size.height > px(150.0);
        let least = hair(w);
        let thick = |b: Border| px(b.width.clamp(1.0, if large { 3.0 } else { 1.6 })).max(least);
        let from = if self.from_text { body } else { sheet };
        let way = if self.from_text { 1.0 } else { -1.0 };
        for turn in [1.0, -1.0] {
            // How far out a side is.
            let out = |b: Option<Border>| {
                let Some(b) = b else { return px(0.0) };
                let apart = if large && b.is_compound() { thick(b) * turn } else { px(0.0) };
                px(b.space * k) * way + apart
            };
            let (left, right) = (from.left() - out(l.left), from.right() + out(l.right));
            let (top, bottom) = (from.top() - out(l.top), from.bottom() + out(l.bottom));
            // The ones that lie also fill the corners.
            let end = |b: Option<Border>| b.map_or(px(0.0), |b| thick(b) / 2.0);
            let (a, z) = (left - end(l.left), right + end(l.right));
            let sides = [
                (l.top, point(a, top), point(z, top)),
                (l.bottom, point(a, bottom), point(z, bottom)),
                (l.left, point(left, top), point(left, bottom)),
                (l.right, point(right, top), point(right, bottom)),
            ];
            let sides = sides.map(|(b, p, q)| (b.map(|b| (b, thick(b))), p, q));
            for (line, p, q) in sides {
                let Some((b, thick)) = line else { continue };
                let double = b.is_compound();
                if turn > 0.0 || (double && large) {
                    let style = if double { LineStyle::Single } else { b.style };
                    stroke(p, q, thick, style, b.color.map_or(on_page().text, page_color), w);
                }
            }
        }
    }

    pub fn picture(&self, wide: f32, high: f32) -> AnyElement {
        let sheet = self.clone();
        canvas(|_, _, _| (), move |b, (), w, _| sheet.draw(b, w)).w(px(wide)).h(px(high)).flex_none().into_any_element()
    }
}

impl NoteSheet {
    /// Where they begin, as a part of the height that there is for text.
    fn top(&self) -> f32 {
        if self.low { 0.78 } else { 0.5 }
    }

    /// Two notes in each column: a mark, and bars for the text.
    fn draw(&self, body: Bounds<Pixels>, from_right: bool, w: &mut Window) {
        let t = on_page();
        // Where something is that stands there when the text begins on the left.
        let place = |x: Pixels, y: Pixels, wide: Pixels, high: Pixels| {
            let x = if from_right { body.left() + body.right() - x - wide } else { x };
            Bounds::new(point(x, y), size(wide, high))
        };
        let high = usual(body.size.height);
        let (bar, pitch) = ((high / 90.0).clamp(1.0, 2.5), high * 0.055);
        let top = body.top() + px(high * self.top());
        if self.line > 0.0 {
            let line = place(body.left(), top, body.size.width * self.line, hair(w));
            w.paint_quad(fill(line, t.text));
        }
        let gap = if self.columns > 1 { body.size.width * 0.06 } else { px(0.0) };
        let wide = (body.size.width + gap) / self.columns as f32 - gap;
        for c in 0..self.columns {
            let left = body.left() + (wide + gap) * c as f32;
            for (i, long) in [0.86, 0.6, 0.8].into_iter().enumerate() {
                let y = top + px(pitch * (i as f32 + 0.7));
                if i != 1 {
                    let mark = place(left, y - px(bar * 0.5), px(bar * 1.6), px(bar * 1.6));
                    w.paint_quad(fill(mark, t.rose).corner_radii(px(bar)));
                }
                let from = left + px(bar * 3.2);
                let text = place(from, y, (wide - px(bar * 3.2)) * long, px(bar));
                w.paint_quad(fill(text, t.accent.opacity(0.45)).corner_radii(px(bar / 2.0)));
            }
        }
    }
}

/// The page as it will be, large next to what it is made of.
pub fn preview(pages: &[Sheet]) -> AnyElement {
    let wide = if pages.len() == 2 { 78.0 } else { 150.0 };
    div()
        .id("preview")
        .role(gpui::Role::Image)
        .aria_label("Preview of the page")
        .h(px(262.0))
        .flex_none()
        .rounded(px(16.0))
        .bg(theme().fill)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .children(pages.iter().map(|p| p.picture(wide, 216.0)))
        .into_any_element()
}
