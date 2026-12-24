//! The structure layer: what pages are made of. Every section has its colour, as in the pane with the
//! pages. Signs on the left of the text name the sections, and signs on its right tell what happens
//! beside them: a break, a header that comes from another section, a picture that hangs on the text.
use crate::{
    kit::{icon, strong, tipped},
    pages::margin_name,
    paint::{View, stroke, trace},
    theme::{raised, theme},
};
use gpui::{
    AnyElement, Bounds, Hsla, IntoElement, PathBuilder, Role, SharedString, Window, div, fill, point, prelude::*, px,
};
use write_doc::format::LineStyle;
use write_layout::{Break, Layout, Rect, Start, Structure, draw::Step};
use write_session::Margin;

/// Signs have words from this scale on, and below the smaller one there are none.
const WORDS: f32 = 0.5;
const SIGNS: f32 = 0.25;
/// Between the text and the signs beside it.
const APART: f32 = 12.0;
/// The size of a sign without words, and the room that words need on either side.
const HIGH: f32 = 24.0;
const NEEDED: (f32, f32) = (104.0, 150.0);

// --- On the page ------------------------------------------------------------------------------------

/// What lies below the text: the area of every section and of the headers in the colour of the section
/// that they come from, and a shade below what a picture hangs on.
pub fn shades(v: &View, s: &Structure, w: &mut Window) {
    let mut shade = |r: Rect, (x, y): (f32, f32), round: f32, ink: Hsla| {
        let b = v.rect(r);
        let more = point(px(x), px(y));
        w.paint_quad(fill(Bounds::from_corners(b.origin - more, b.bottom_right() + more), ink).corner_radii(px(round)));
    };
    for a in &s.sections {
        shade(a.rect, (8.0, 0.0), 8.0, theme().section(a.section).soft);
    }
    for m in &s.margins {
        shade(m.rect, (8.0, 3.0), 8.0, theme().section(m.from).soft);
    }
    for r in s.holds.iter().flat_map(|h| &h.lines) {
        shade(*r, (3.0, 0.0), 4.0, theme().rose.opacity(0.13));
    }
}

/// What lies on the text: a line where something is broken off, and one from a picture to its text.
pub fn marks(v: &View, s: &Structure, w: &mut Window) {
    for b in &s.breaks {
        let next = s.sections.iter().rfind(|a| a.rect.bottom() <= b.y + 0.1);
        let ink = match (b.what, next) {
            (Break::Section(_), Some(a)) => theme().section(a.section + 1).strong,
            _ => theme().quiet,
        };
        let (gap, past) = (px(4.0), px(APART));
        let (from, to) = (v.at(b.from, b.y), v.at(b.to, b.y));
        stroke(point(from.x + gap, from.y), point(to.x + past, to.y), px(1.5), LineStyle::Dashed, ink, w);
    }
    for (h, p) in s.holds.iter().flat_map(|h| h.pictures.iter().map(move |p| (h, p.rect))) {
        let Some(Tie { from: a, to: z, bow }) = tie(&h.lines, p) else { continue };
        let ink = theme().rose;
        let steps = [Step::Move(a.0, a.1), Step::Cubic(a.0 + bow.0, a.1 + bow.1, z.0 - bow.0, z.1 - bow.1, z.0, z.1)];
        if let Some(path) = trace(&steps, PathBuilder::stroke(px(1.5)), |x, y| v.at(x, y)) {
            w.paint_path(path, ink);
        }
        for (x, y) in [a, z] {
            let (at, r) = (v.at(x, y), point(px(3.5), px(3.5)));
            w.paint_quad(fill(Bounds::from_corners(at - r, at + r), ink).corner_radii(px(3.5)));
        }
    }
}

/// A line from some text to the picture that hangs on it.
struct Tie {
    from: (f32, f32),
    to: (f32, f32),
    /// How far it goes straight on at both ends.
    bow: (f32, f32),
}

/// The line between a picture and its text. There is none when the picture lies on that text.
fn tie(text: &[Rect], p: Rect) -> Option<Tie> {
    let far = |r: &Rect| {
        let apart = |a: f32, z: f32, b: f32, y: f32| (b - z).max(a - y).max(0.0);
        apart(r.x, r.right(), p.x, p.right()) + apart(r.y, r.bottom(), p.y, p.bottom())
    };
    let r = text.iter().min_by(|a, b| far(a).total_cmp(&far(b)))?;
    // The place along an edge that is closest to the middle of the other.
    let along = |a: f32, z: f32, to: f32| to.clamp((a + 6.0).min((a + z) / 2.0), (z - 6.0).max((a + z) / 2.0));
    let ((rx, ry), (px, py)) = (r.middle(), p.middle());
    let across = |from: f32, to: f32| Tie {
        from: (from, along(r.y, r.bottom(), py)),
        to: (to, along(p.y, p.bottom(), ry)),
        bow: ((to - from) / 2.0, 0.0),
    };
    let down = |from: f32, to: f32| Tie {
        from: (along(r.x, r.right(), px), from),
        to: (along(p.x, p.right(), rx), to),
        bow: (0.0, (to - from) / 2.0),
    };
    match () {
        _ if p.x >= r.right() => Some(across(r.right(), p.x)),
        _ if p.right() <= r.x => Some(across(r.x, p.right())),
        _ if p.y >= r.bottom() => Some(down(r.bottom(), p.y)),
        _ if p.bottom() <= r.y => Some(down(r.y, p.bottom())),
        _ => None,
    }
}

// --- Beside the page ----------------------------------------------------------------------------------

/// Where a page is on the desk, and how far signs may go on either side of it.
pub struct Room {
    pub paper: Rect,
    pub left: f32,
    pub right: f32,
    /// Pixels per point.
    pub factor: f32,
    pub scale: f32,
}

struct Sign {
    /// The height that it is about, from the top of the desk.
    y: f32,
    image: &'static str,
    ink: Hsla,
    ground: Hsla,
    name: SharedString,
    more: Option<SharedString>,
}

impl Sign {
    fn high(&self, words: bool) -> f32 {
        if words && self.more.is_some() { 40.0 } else { HIGH }
    }
}

/// The signs beside a page.
pub fn signs(layout: &Layout, page: usize, s: &Structure, room: &Room) -> Vec<AnyElement> {
    if room.scale < SIGNS {
        return vec![];
    }
    let (t, k) = (theme(), room.factor);
    let y = |v: f32| room.paper.y + v * k;
    let sections = s.sections.iter().map(|a| {
        let (tint, setup) = (t.section(a.section), &layout.sections[a.section]);
        let (image, more) = match (setup.size.0 > setup.size.1, setup.columns.len()) {
            (true, 1) => ("rectangle", "Landscape".to_string()),
            (false, 1) => ("file", "Portrait".into()),
            (_, 2) => ("columns", "Two columns".into()),
            (_, 3) => ("columns", "Three columns".into()),
            (_, n) => ("columns", format!("{n} columns")),
        };
        Sign {
            y: y(a.rect.y),
            image,
            ink: tint.strong,
            ground: tint.soft,
            name: format!("Section {}", a.section + 1).into(),
            more: a.begins.then(|| more.into()),
        }
    });
    let mut right: Vec<Sign> = Vec::new();
    if layout.sections.len() > 1 {
        right.extend(s.margins.iter().map(|m| {
            let (section, tint) = (layout.pages[page].section, t.section(m.from));
            let what = margin_name(&Margin { page, footer: m.footer, which: m.which, section, from: m.from });
            let (image, word) = match (m.from == section, m.footer) {
                (false, _) => ("link-simple", "follows"),
                (true, false) => ("page-header", "of"),
                (true, true) => ("page-footer", "of"),
            };
            let name = format!("{what} {word} Section {}", m.from + 1).into();
            Sign { y: y(m.rect.middle().1) - HIGH / 2.0, image, ink: tint.text, ground: tint.soft, name, more: None }
        }));
    }
    right.extend(s.breaks.iter().map(|b| {
        let name = match b.what {
            Break::Page => "Page break",
            Break::Column => "Column break",
            Break::Before => "Starts a new page",
            Break::Section(Start::Continuous) => "Section break, same page",
            Break::Section(Start::NextPage) => "Section break, next page",
            Break::Section(Start::NextColumn) => "Section break, next column",
            Break::Section(Start::EvenPage) => "Section break, even page",
            Break::Section(Start::OddPage) => "Section break, odd page",
        };
        Sign {
            y: y(b.y) - HIGH / 2.0,
            image: "page-break",
            ink: t.quiet,
            ground: t.surface,
            name: name.into(),
            more: None,
        }
    }));
    for h in &s.holds {
        let at = y(h.lines.first().map_or(0.0, |r| r.middle().1)) - HIGH / 2.0;
        // Pictures that hang on the same text have one sign.
        for (moves, image, name) in
            [(true, "anchor-simple", "Moves with this text"), (false, "push-pin-simple", "Keeps its place on the page")]
        {
            if h.pictures.iter().any(|p| p.moves == moves) {
                right.push(Sign { y: at, image, ink: t.rose, ground: t.surface, name: name.into(), more: None });
            }
        }
    }
    right.sort_by(|a, b| a.y.total_cmp(&b.y));
    let edges = s.sections.iter().map(|a| (a.rect.x, a.rect.right()));
    let body = layout.pages[page].body;
    let (from, to) = edges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or((body.x, body.right()));
    let x = |v: f32| room.paper.x + v * k;
    // Where there is no room beside the text, a sign goes to the edge of the desk.
    let from = (x(from) - APART).max(room.left + HIGH);
    let to = (x(to) + APART).min(room.right - HIGH);
    let words = |wide: f32, needed: f32| room.scale >= WORDS && wide >= needed;
    let left = column(sections.collect(), true, (room.left, from), words(from - room.left, NEEDED.0));
    left.chain(column(right, false, (to, room.right), words(room.right - to, NEEDED.1))).collect()
}

/// Signs one below the other, as close to their height as the others let them be.
fn column(all: Vec<Sign>, left: bool, (from, to): (f32, f32), words: bool) -> impl Iterator<Item = AnyElement> {
    let mut free = f32::MIN;
    all.into_iter().map(move |s| {
        let y = s.y.max(free);
        free = y + s.high(words) + 4.0;
        let place = div().absolute().left(px(from)).w(px(to - from)).top(px(y)).flex();
        place.when(left, |d| d.justify_end()).child(show(s, words)).into_any_element()
    })
}

fn show(s: Sign, words: bool) -> AnyElement {
    let t = theme();
    let (high, name) = (s.high(words), s.name.clone());
    let said: SharedString = match &s.more {
        Some(more) => format!("{name}, {more}").into(),
        None => name.clone(),
    };
    let sign = div()
        .id(name.clone())
        .role(Role::Note)
        .aria_label(said.clone())
        .debug_selector({
            let name = name.to_string();
            move || name.clone()
        })
        .flex_none()
        .max_w_full()
        .h(px(high))
        .min_w(px(HIGH))
        .flex()
        .items_center()
        .gap(px(6.0))
        .rounded(px(HIGH / 2.0))
        .bg(s.ground)
        .shadow(raised())
        .text_size(px(12.0))
        .line_height(px(15.0))
        .text_color(t.text)
        .cursor_default();
    let more = s.more.clone().map(|m| {
        let name = m.to_string();
        div().debug_selector(move || name.clone()).truncate().text_color(t.quiet).child(m)
    });
    let sign = if words {
        sign.pl(px(8.0))
            .pr(px(11.0))
            .child(icon(s.image, 14.0, s.ink))
            .child(div().min_w_0().flex().flex_col().child(strong(div()).truncate().child(name)).children(more))
    } else {
        tipped(sign.justify_center().child(icon(s.image, 14.0, s.ink)), said)
    };
    sign.into_any_element()
}
