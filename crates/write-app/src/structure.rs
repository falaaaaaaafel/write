//! The structure layer: what pages are made of. Every section has its colour, as in the pane with the
//! pages. Signs on the left of the text name the sections, and signs on its right tell what happens
//! beside them: a break, a header that comes from another section, a picture that hangs on the text.
use crate::{
    kit::{icon, strong, tipped},
    pages::margin_name,
    paint::{View, stroke, trace},
    size,
    theme::{on_page, raised, theme},
};
use gpui::{
    AnyElement, Bounds, ElementId, Hsla, IntoElement, PathBuilder, Role, SharedString, Window, div, fill, point,
    prelude::*, px,
};
use std::collections::HashSet;
use write_doc::format::LineStyle;
use write_layout::{Break, BreakAt, Layout, MarginAt, Rect, SectionAt, Start, Structure, object::Step};
use write_session::Margin;

/// Signs have words from this scale on, and below the smaller one there are none.
const WORDS: f32 = 0.5;
const SIGNS: f32 = 0.25;
/// Between the text and the signs beside it.
const APART: f32 = 12.0;
/// The size of a sign without words, and the room that words need on either side.
const HIGH: f32 = 24.0;
const NEEDED: (f32, f32) = (104.0, 200.0);
/// How far a sign may be from the height that it is about. One that would be pushed further by others is
/// told by the one before it, which counts it.
const DRIFT: f32 = HIGH + 4.0;
/// How many of those are named.
const NAMED: usize = 12;
/// How many lines are drawn on a page. Nobody can tell more of them apart.
const LINES: usize = 200;

// --- On the page ------------------------------------------------------------------------------------

/// What lies below the text: the area of every section and of the headers in the colour of the section
/// that they come from, and a shade below what a picture hangs on.
pub fn shades(v: &View, s: &Structure, w: &mut Window) {
    let mut shade = |r: Rect, (x, y): (f32, f32), round: f32, ink: Hsla| {
        let b = v.rect(r);
        let more = point(px(x), px(y));
        w.paint_quad(fill(Bounds::from_corners(b.origin - more, b.bottom_right() + more), ink).corner_radii(px(round)));
    };
    // One without height lies in the same place as the next.
    for a in s.sections.iter().filter(|a| a.rect.h > 0.0) {
        shade(a.rect, (8.0, 0.0), 8.0, on_page().section(a.section).soft);
    }
    for m in &s.margins {
        shade(m.rect, (8.0, 3.0), 8.0, on_page().section(m.from).soft);
    }
    for r in s.holds.iter().flat_map(|h| &h.lines) {
        shade(*r, (3.0, 0.0), 4.0, on_page().rose.opacity(0.13));
    }
}

/// What lies on the text: a line where something is broken off, and one from a picture to its text.
pub fn marks(v: &View, s: &Structure, w: &mut Window) {
    let mut drawn: HashSet<[i32; 3]> = HashSet::new();
    let apart = |b: &&BreakAt| drawn.insert([b.from, b.to, b.y].map(|n| n.round() as i32));
    for b in s.breaks.iter().filter(apart).take(LINES) {
        let ink = b.next.map_or(on_page().quiet, |n| on_page().section(n).strong);
        let (from, to) = (v.at(b.from, b.y), v.at(b.to, b.y));
        // Away from the text and past the edge, on whichever side that is.
        let way = if b.to < b.from { -1.0 } else { 1.0 };
        let ends = [point(from.x + px(4.0 * way), from.y), point(to.x + size::px(APART * way), to.y)];
        let [a, z] = if way < 0.0 { [ends[1], ends[0]] } else { ends };
        stroke(a, z, px(1.5), LineStyle::Dashed, ink, w);
    }
    for (h, p) in s.holds.iter().flat_map(|h| h.pictures.iter().map(move |p| (h, p.rect))).take(LINES) {
        let Some(Tie { from: a, to: z, bow }) = tie(&h.lines, p) else { continue };
        let ink = on_page().rose;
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

/// Where a page is on the desk, and how far signs may go on either side of it, in pixels of the usual size.
pub struct Room {
    pub paper: Rect,
    pub left: f32,
    pub right: f32,
    /// Pixels per point.
    pub factor: f32,
    pub scale: f32,
}

/// What a sign is about.
#[derive(Clone, Copy)]
enum About {
    Section(SectionAt),
    Margin(MarginAt),
    Break(Break),
    /// Pictures that hang on some text, and whether they move with it.
    Pictures(bool),
}

struct Sign {
    image: &'static str,
    ink: Hsla,
    ground: Hsla,
    name: SharedString,
    more: Option<SharedString>,
}

impl About {
    /// How high its sign is.
    fn high(self, words: bool) -> f32 {
        let two = matches!(self, About::Section(SectionAt { begins: true, .. }));
        if words && two { 40.0 } else { HIGH }
    }

    fn sign(self, layout: &Layout, page: usize) -> Sign {
        let t = theme();
        let of = |image, ink, ground, name: SharedString| Sign { image, ink, ground, name, more: None };
        match self {
            About::Section(a) => {
                let (tint, setup) = (t.section(a.section), &layout.sections[a.section]);
                let (image, more) = match (setup.size.0 > setup.size.1, setup.columns.len()) {
                    (true, 1) => ("rectangle", "Landscape".to_string()),
                    (false, 1) => ("file", "Portrait".into()),
                    (_, 2) => ("columns", "Two columns".into()),
                    (_, 3) => ("columns", "Three columns".into()),
                    (_, n) => ("columns", format!("{n} columns")),
                };
                let name = format!("Section {}", a.section + 1).into();
                Sign { more: a.begins.then(|| more.into()), ..of(image, tint.strong, tint.soft, name) }
            }
            About::Margin(m) => {
                let (section, tint) = (layout.pages[page].section, t.section(m.from));
                let what = margin_name(&Margin { page, footer: m.footer, which: m.which, section, from: m.from });
                let (image, word) = match (m.from == section, m.footer) {
                    (false, _) => ("link-simple", "follows"),
                    (true, false) => ("page-header", "of"),
                    (true, true) => ("page-footer", "of"),
                };
                of(image, tint.text, tint.soft, format!("{what} {word} Section {}", m.from + 1).into())
            }
            About::Break(what) => {
                let name = match what {
                    Break::Page => "Page break",
                    Break::Column => "Column break",
                    Break::Before => "Starts a new page",
                    Break::Section(Start::Continuous) => "Section break, same page",
                    Break::Section(Start::NextPage) => "Section break, next page",
                    Break::Section(Start::NextColumn) => "Section break, next column",
                    Break::Section(Start::EvenPage) => "Section break, even page",
                    Break::Section(Start::OddPage) => "Section break, odd page",
                };
                of("page-break", t.quiet, t.surface, name.into())
            }
            About::Pictures(true) => of("anchor-simple", t.rose, t.surface, "Moves with this text".into()),
            About::Pictures(false) => of("push-pin-simple", t.rose, t.surface, "Keeps its place on the page".into()),
        }
    }
}

/// The signs beside a page.
pub fn signs(layout: &Layout, page: usize, s: &Structure, room: &Room) -> Vec<AnyElement> {
    if room.scale < SIGNS {
        return vec![];
    }
    let k = room.factor;
    let y = |v: f32| room.paper.y + v * k;
    let sections = s.sections.iter().map(|a| (y(a.rect.y), About::Section(*a))).collect();
    let mut right: Vec<(f32, About)> = Vec::new();
    if layout.sections.len() > 1 {
        right.extend(s.margins.iter().map(|m| (y(m.rect.middle().1) - HIGH / 2.0, About::Margin(*m))));
    }
    right.extend(s.breaks.iter().map(|b| (y(b.y) - HIGH / 2.0, About::Break(b.what))));
    for h in &s.holds {
        let at = y(h.lines.first().map_or(0.0, |r| r.middle().1)) - HIGH / 2.0;
        // Pictures that hang on the same text have one sign.
        let kinds = [true, false].into_iter().filter(|moves| h.pictures.iter().any(|p| p.moves == *moves));
        right.extend(kinds.map(|moves| (at, About::Pictures(moves))));
    }
    right.sort_by(|a, b| a.0.total_cmp(&b.0));
    let edges = s.sections.iter().map(|a| (a.rect.x, a.rect.right()));
    let body = layout.pages[page].body;
    let (from, to) = edges.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or((body.x, body.right()));
    let x = |v: f32| room.paper.x + v * k;
    let sides = [
        Side { name: "left", from: room.left, to: x(from) - APART, needed: NEEDED.0, all: sections },
        Side { name: "right", from: x(to) + APART, to: room.right, needed: NEEDED.1, all: right },
    ];
    sides.into_iter().flat_map(|side| side.show(layout, page, room)).collect()
}

/// The signs on one side of the text.
struct Side {
    name: &'static str,
    from: f32,
    to: f32,
    /// How much room words take there.
    needed: f32,
    /// The height that each is about, from the top of the desk down.
    all: Vec<(f32, About)>,
}

impl Side {
    /// Signs one below the other, as close to their height as the others let them be. None lies on the
    /// text: where there is no room beside it, one has to scroll.
    fn show(self, layout: &Layout, page: usize, room: &Room) -> Vec<AnyElement> {
        let wide = self.to - self.from;
        if wide < HIGH {
            return vec![];
        }
        let words = room.scale >= WORDS && wide >= self.needed;
        // Each with those that it tells besides itself: the first of them, and how many there are.
        let mut out: Vec<(f32, About, Vec<About>, usize)> = Vec::new();
        for (at, about) in self.all {
            let free = out.last().map_or(f32::MIN, |(y, a, ..)| y + a.high(words) + 4.0);
            let y = at.max(free);
            let fits = y - at <= DRIFT && (y == at || y + about.high(words) <= room.paper.bottom());
            match out.last_mut().filter(|_| !fits) {
                Some((.., named, count)) => {
                    if named.len() < NAMED {
                        named.push(about);
                    }
                    *count += 1;
                }
                None => out.push((y, about, vec![], 0)),
            }
        }
        let left = self.name == "left";
        let one = |(n, (y, about, named, count)): (usize, (f32, About, Vec<About>, usize))| {
            let named = named.into_iter().map(|a| a.sign(layout, page).name).collect();
            let id = (ElementId::from((self.name, page)), n.to_string());
            let sign = show(id.into(), about.sign(layout, page), about.high(words), (named, count), words);
            let place = div().absolute().left(size::px(self.from)).w(size::px(wide)).top(size::px(y)).flex();
            place.when(left, |d| d.justify_end()).child(sign).into_any_element()
        };
        out.into_iter().enumerate().map(one).collect()
    }
}

/// What a sign says of others: "Section 2, Section break, same page (3) and 7 more".
fn listed(names: &[SharedString], count: usize) -> String {
    let mut out = String::new();
    for same in names.chunk_by(|a, b| a == b) {
        out += &format!(", {}", same[0]);
        if same.len() > 1 {
            out += &format!(" ({})", same.len());
        }
    }
    if count > names.len() {
        out += &format!(" and {} more", count - names.len());
    }
    out
}

fn show(id: ElementId, s: Sign, high: f32, (others, count): (Vec<SharedString>, usize), words: bool) -> AnyElement {
    let t = theme();
    let name = s.name.clone();
    let more = s.more.iter().map(|m| format!(", {m}")).collect::<String>();
    let said: SharedString = format!("{name}{more}{}", listed(&others, count)).into();
    let sign = div()
        .id(id)
        .role(Role::Note)
        .aria_label(said.clone())
        .debug_selector({
            let name = name.to_string();
            move || name.clone()
        })
        .flex_none()
        .max_w_full()
        .h(size::px(high))
        .min_w(size::px(HIGH))
        .flex()
        .items_center()
        .gap(size::px(6.0))
        .rounded(size::px(HIGH / 2.0))
        .bg(s.ground)
        .shadow(raised())
        .text_size(size::px(12.0))
        .line_height(size::px(15.0))
        .text_color(t.text)
        .cursor_default();
    let more = s.more.clone().map(|m| {
        let name = m.to_string();
        div().debug_selector(move || name.clone()).truncate().text_color(t.quiet).child(m)
    });
    let rest = (count > 0).then(|| div().flex_none().text_color(t.quiet).child(format!("+{count}")));
    let sign = if words {
        sign.pl(size::px(8.0))
            .pr(size::px(11.0))
            .child(icon(s.image, 14.0, s.ink))
            .child(div().min_w_0().flex().flex_col().child(strong(div()).truncate().child(name)).children(more))
            .children(rest)
    } else {
        sign.justify_center().child(icon(s.image, 14.0, s.ink))
    };
    tipped(sign, said).into_any_element()
}
