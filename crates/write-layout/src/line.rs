//! Breaks a paragraph into lines and answers where in them a character is.
use crate::shape::{Cluster, Force, Kind, Object, Shaped};
use std::{ops::Range, sync::Arc};
use write_doc::{
    format::{Align, CellText, LineHeight, ParaFormat, TabAlign},
    model::Para,
};

/// A paragraph broken into lines for one width.
#[derive(Debug)]
pub struct ParaBox {
    pub para: Arc<Para>,
    pub shaped: Arc<Shaped>,
    pub format: Arc<ParaFormat>,
    /// What the table around it adds to its look.
    pub cell: Option<Arc<CellText>>,
    pub lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct Line {
    /// From the top of the first line of the paragraph.
    pub top: f32,
    pub height: f32,
    /// From the top of the line down to where the letters stand.
    pub base: f32,
    /// The part of the height that has to fit on the page (PG-09).
    pub need: f32,
    /// More than one when the text goes around something.
    pub pieces: Vec<Piece>,
    /// The first cluster on this line.
    pub from: usize,
    /// Characters of the paragraph on this line.
    pub chars: Range<u32>,
    /// Set when the line ends because the text says so.
    pub force: Option<Force>,
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub x: f32,
    /// Without the spaces at the end.
    pub width: f32,
    /// From left to right.
    pub items: Vec<Item>,
}

/// Neighbouring clusters that run in one direction with the same stretch.
#[derive(Clone, Debug)]
pub struct Item {
    pub clusters: Range<usize>,
    pub x: f32,
    pub width: f32,
    pub rtl: bool,
    /// Extra width of every stretchable cluster.
    pub gap: f32,
    /// The sign that fills the width of a tab.
    pub leader: Option<char>,
}

/// What the lines of a paragraph depend on besides the paragraph.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub width: f32,
    pub mode: u32,
    pub default_tab: f32,
    /// Distance between the lines of the page grid, when the section has one.
    pub grid: Option<f32>,
}

/// Finds room for a line: given its top and height, the top where there is room and the free
/// stretches there, from left to right.
pub type Room<'a> = dyn FnMut(f32, f32) -> (f32, Vec<(f32, f32)>) + 'a;

/// Text is not put into gaps this narrow (FL-07).
const NARROW: f32 = 17.5;
const EPS: f32 = 0.01;

struct Breaker<'a> {
    s: &'a Shaped,
    f: &'a ParaFormat,
    r: Rules,
}

struct Fill {
    end: usize,
    tabs: Vec<Stop>,
    /// How far to the right it may go, which is past the indent after some tabs.
    limit: f32,
    force: Option<Force>,
}

/// Where a tab goes to.
struct Stop {
    /// Its cluster.
    tab: usize,
    width: f32,
    /// How far to the right the text after it may go.
    reach: f32,
    /// Whether the text after it goes to the left from there.
    backs: bool,
    leader: Option<char>,
}

/// Breaks a paragraph from cluster `start` on. Without `room` every line has the full width.
pub fn break_lines(
    s: &Shaped,
    f: &ParaFormat,
    r: Rules,
    start: usize,
    mut room: Option<&mut Room>,
) -> (Vec<Line>, f32) {
    let b = Breaker { s, f, r };
    let mut lines: Vec<Line> = Vec::new();
    let (mut from, mut y) = (start, 0.0);
    if s.hidden {
        return (lines, 0.0);
    }
    loop {
        let first = from == 0;
        let start = f.left + if first { f.first - s.back } else { 0.0 };
        let limit = (r.width - f.right).max(start + 1.0);
        let guess = b.height(from..(from + 1).min(s.clusters.len()), false).0;
        let (mut top, mut slots) = (y, vec![(0.0, r.width)]);
        if let Some(room) = &mut room {
            (top, slots) = room(y, guess);
        }
        let mut pieces = Vec::new();
        let mut at = from;
        let mut force = None;
        let whole = slots.len() == 1 && slots[0].0 <= 0.0 && slots[0].1 >= r.width - EPS;
        for (n, (a, z)) in slots.iter().enumerate() {
            // Right-to-left paragraphs are worked out as if mirrored.
            let (a, z) = if f.bidi { (r.width - z, r.width - a) } else { (*a, *z) };
            let (x0, x1) = (if whole { start } else { start.max(a) }, if whole { limit } else { limit.min(z) });
            if !whole && x1 - x0 <= NARROW {
                continue;
            }
            let Some(fill) = b.fill(at, x0, x1, !whole) else { continue };
            let last = fill.end == s.clusters.len();
            pieces.push(b.place(at..fill.end, x0, x1, &fill, last));
            (at, force) = (fill.end, fill.force);
            if last || force.is_some() || n + 1 == slots.len() {
                break;
            }
        }
        if pieces.is_empty() {
            if whole || s.clusters.is_empty() {
                pieces.push(b.place(
                    from..from,
                    start,
                    limit,
                    &Fill { end: from, tabs: vec![], limit, force: None },
                    true,
                ));
            } else {
                // Nothing fits beside the object, so try a little further down.
                y = top + guess.max(1.0);
                if y < 20_000.0 {
                    continue;
                }
                room = None;
                continue;
            }
        }
        let end = at;
        let last = end == s.clusters.len();
        // What comes after such a break is a line of its own, even when there is nothing (SC-11). A page
        // break keeps the end of the paragraph with it (SP-11).
        let parts = matches!(force, Some(Force::Line | Force::Column));
        let marked = last && !parts;
        let (height, base, need) = b.height(from..end, marked);
        let begin = s.clusters.get(from.max(s.label)).map_or(s.len, |c| c.at);
        let stop = if last { s.len } else { s.clusters[end].at };
        let begin = if first { 0 } else { begin };
        lines.push(Line { top, height, base, need, pieces, from, chars: begin..stop.max(begin), force });
        y = top + height;
        from = end;
        if last {
            if parts {
                let (height, base, need) = b.height(end..end, true);
                let limit = (r.width - f.right).max(f.left + 1.0);
                let none = Fill { end, tabs: vec![], limit, force: None };
                let piece = b.place(end..end, f.left, limit, &none, true);
                lines.push(Line {
                    top: y,
                    height,
                    base,
                    need,
                    pieces: vec![piece],
                    from: end,
                    chars: s.len..s.len,
                    force: None,
                });
                y += height;
            }
            return (lines, y);
        }
    }
}

/// The width of the longest word and of the whole text on one line, for sizing table columns.
pub fn extent(s: &Shaped, f: &ParaFormat, default_tab: f32) -> (f32, f32) {
    let side = f.left + f.right;
    let (mut word, mut line, mut longest_word, mut longest) = (0.0f32, f.first - s.back, 0.0f32, 0.0f32);
    let mut spaces = 0.0;
    for (i, c) in s.clusters.iter().enumerate() {
        match c.kind {
            Kind::Space => spaces += c.width,
            Kind::Tab => {
                let x = f.left + line;
                let hang = if i <= s.label && f.first < 0.0 { Some(f.left) } else { None };
                let stop = f.stops().map(|t| t.at).chain(hang).find(|t| *t > x + EPS);
                line = stop.unwrap_or(((x / default_tab).floor() + 1.0) * default_tab) - f.left;
            }
            Kind::Break(_) => {
                longest = longest.max(line);
                (line, spaces) = (0.0, 0.0);
            }
            Kind::SoftHyphen => {}
            _ => {
                line += spaces + c.width;
                spaces = 0.0;
                word += c.width;
            }
        }
        longest_word = longest_word.max(word);
        if c.breaks || matches!(c.kind, Kind::Space | Kind::Tab | Kind::Break(_)) {
            word = 0.0;
        }
    }
    (longest_word + side.max(0.0), longest.max(line) + side)
}

impl Breaker<'_> {
    /// Takes as many clusters as fit from `x0` to `limit`. In a gap beside an object, `None` means
    /// that not even one word fits.
    fn fill(&self, from: usize, x0: f32, mut limit: f32, gap: bool) -> Option<Fill> {
        let c = &self.s.clusters;
        let mut x = x0;
        let mut tabs: Vec<Stop> = Vec::new();
        // The last place where the line may end, and where that is.
        let mut last: Option<(usize, f32)> = None;
        // Width of the spaces that could shrink, since the last tab.
        let mut spaces = 0.0;
        let mut i = from;
        let stop = |end: usize, mut tabs: Vec<Stop>, limit, force| {
            tabs.retain(|t| t.tab < end);
            Some(Fill { end, tabs, limit, force })
        };
        // Text after a tab may go on to the margin, unless something stands in its way before.
        let margin = if limit < self.r.width - self.f.right - EPS { limit } else { limit.max(self.r.width) };
        while i < c.len() {
            match c[i].kind {
                Kind::Break(f) => return stop(i + 1, tabs, limit, Some(f)),
                Kind::Tab | Kind::Object(_) if self.is_tab(i) => {
                    let Some(to) = self.tab(i, x, (limit, margin), from) else {
                        // TB-10: no room is left for the tab itself after what a stop puts against the margin. It
                        // takes the word or the tab before it along.
                        if x > limit - EPS && c[i - 1].kind != Kind::Space && tabs.last().is_some_and(|t| t.backs) {
                            let word = (from + 1..i).rev().find(|n| c[n - 1].breaks || self.is_tab(n - 1));
                            return stop(word.unwrap_or(i), tabs, limit, None);
                        }
                        // TB-04: the text after the tab goes to the next line.
                        return stop(i + 1, tabs, limit, None);
                    };
                    limit = limit.max(to.reach);
                    x += to.width;
                    tabs.push(to);
                    spaces = 0.0;
                    last = Some((i + 1, x));
                }
                Kind::Space => {
                    x += c[i].width;
                    spaces += c[i].width;
                    if c[i].breaks {
                        last = Some((i + 1, x));
                    }
                }
                Kind::SoftHyphen => {
                    if x + c[i].width <= limit + EPS {
                        last = Some((i + 1, x));
                    }
                }
                _ if x + c[i].width > limit + EPS => {
                    if let Some((end, at)) = last {
                        if let Some(e) = self.squeeze(end, at, spaces, limit) {
                            return stop(e, tabs, limit, None);
                        }
                        return stop(end, tabs, limit, None);
                    }
                    if gap {
                        return None;
                    }
                    return stop(i.max(from + 1), tabs, limit, None);
                }
                _ => {
                    x += c[i].width;
                    if c[i].breaks {
                        last = Some((i + 1, x));
                    }
                }
            }
            i += 1;
        }
        stop(i, tabs, limit, None)
    }

    /// JU-01: a word that is slightly too long stays on a justified line when the spaces before it
    /// can shrink to three quarters. Returns the end of the line.
    fn squeeze(&self, word: usize, x: f32, spaces: f32, limit: f32) -> Option<usize> {
        if self.f.align != Align::Justify || self.r.mode < 15 {
            return None;
        }
        let c = &self.s.clusters;
        let (mut end, mut w) = (word, 0.0);
        while end < c.len() && !matches!(c[end].kind, Kind::Space | Kind::Tab | Kind::Break(_)) {
            if c[end].kind != Kind::SoftHyphen {
                w += c[end].width;
            }
            end += 1;
            if c[end - 1].breaks {
                break;
            }
        }
        if x + w - spaces * 0.25 > limit || x + w / 2.0 > limit {
            return None;
        }
        while end < c.len() && c[end].kind == Kind::Space {
            end += 1;
        }
        Some(end)
    }

    fn is_tab(&self, i: usize) -> bool {
        match self.s.clusters[i].kind {
            Kind::Tab => true,
            Kind::Object(o) => matches!(self.s.objects[usize::from(o)], Object::Align(..)),
            _ => false,
        }
    }

    /// Where the tab at `i` goes to when it starts at `x`. `None` when it does not fit. `edges` are where the
    /// text ends without tabs, and the margin.
    fn tab(&self, i: usize, x: f32, edges: (f32, f32), line_start: usize) -> Option<Stop> {
        let (limit, margin) = edges;
        let after = || self.until_tab(i + 1);
        if let Kind::Object(o) = self.s.clusters[i].kind
            && let Object::Align(to, leader) = self.s.objects[usize::from(o)]
        {
            // TB-07: measured from the margins.
            let (w, _) = after();
            let target = match to {
                0 => 0.0,
                1 => (self.r.width - w) / 2.0,
                _ => self.r.width - w,
            };
            return Some(Stop { tab: i, width: (target - x).max(0.0), reach: limit, backs: to > 0, leader });
        }
        let modern = self.r.mode >= 15;
        let set = self.f.stops().find(|t| t.at > x + EPS);
        // A hanging indent works like a tab stop (TB-03).
        let hang = (self.f.first < 0.0 || line_start == 0 && x < self.f.left)
            .then_some(self.f.left)
            .filter(|h| *h > x + EPS && set.is_none_or(|t| t.at > *h));
        let (at, align, leader) = match (hang, set) {
            (Some(h), _) => (h, TabAlign::Left, None),
            (_, Some(t)) => (t.at, t.align, t.leader),
            _ => {
                let d = self.r.default_tab;
                (((x / d + 0.001).floor() + 1.0) * d, TabAlign::Left, None)
            }
        };
        if align == TabAlign::Left {
            if at > limit + EPS && modern && x > self.f.left + EPS {
                return None;
            }
            return Some(Stop { tab: i, width: at - x, reach: limit, backs: false, leader });
        }
        // TB-05: a stop outside the margin moves to it. One past the indent, where the page numbers of
        // a table of contents stand, does not.
        let at = if modern { at.min(margin) } else { at };
        let (w, decimal) = after();
        let before = match align {
            TabAlign::Center => w / 2.0,
            TabAlign::Decimal => decimal,
            _ => w,
        };
        let mut width = (at - x - before).max(0.0);
        if align == TabAlign::Center && x + width + w > margin && modern {
            width = (margin - x - w).max(0.0);
        }
        let reach = if at <= limit {
            limit
        } else if align == TabAlign::Right {
            at
        } else {
            x + width + w
        };
        Some(Stop { tab: i, width, reach, backs: true, leader })
    }

    /// Width of the text from `i` to the next tab or break, and the part before its decimal point.
    fn until_tab(&self, i: usize) -> (f32, f32) {
        let (mut w, mut spaces, mut decimal) = (0.0, 0.0, None);
        for (n, c) in self.s.clusters.iter().enumerate().skip(i) {
            if matches!(c.kind, Kind::Break(_)) || self.is_tab(n) {
                break;
            }
            match c.kind {
                Kind::Space => spaces += c.width,
                Kind::SoftHyphen => {}
                _ => {
                    // The last point or comma counts, so that thousands are left alone.
                    let ch = self.char_at(c);
                    if matches!(ch, Some('.' | ',')) {
                        decimal = Some(w + spaces);
                    }
                    w += spaces + c.width;
                    spaces = 0.0;
                }
            }
        }
        (w, decimal.unwrap_or(w))
    }

    fn char_at(&self, c: &Cluster) -> Option<char> {
        self.s.points.iter().find(|(at, _)| *at == c.at).map(|(_, c)| *c)
    }

    /// Puts clusters in place between `x0` and `limit`.
    fn place(&self, range: Range<usize>, x0: f32, limit: f32, fill: &Fill, last: bool) -> Piece {
        let c = &self.s.clusters;
        let base = u8::from(self.f.bidi);
        let mut content = range.end;
        while content > range.start && matches!(c[content - 1].kind, Kind::Space | Kind::Break(_)) {
            content -= 1;
        }
        let width_of = |i: usize| {
            if self.is_tab(i) {
                fill.tabs.iter().find(|t| t.tab == i).map_or(0.0, |t| t.width)
            } else if c[i].kind == Kind::SoftHyphen && i + 1 != content {
                0.0
            } else {
                c[i].width
            }
        };
        let width: f32 = (range.start..content).map(width_of).sum();
        let trailing: f32 = (content..range.end).map(width_of).sum();
        let free = fill.limit - x0 - width;
        // Only what follows the last tab is stretched.
        let from = fill.tabs.last().map_or(range.start, |t| t.tab + 1).max(self.s.label.min(content));
        let stretched = match self.f.align {
            Align::Justify => !last || free < 0.0 && fill.tabs.is_empty(),
            Align::Distribute => true,
            _ => false,
        } && !matches!(fill.force, Some(Force::Page | Force::Column));
        let slack = (from..content.saturating_sub(1)).filter(|i| c[*i].stretch).count();
        let gap = if stretched && slack > 0 { free / slack as f32 } else { 0.0 };

        // Runs of one direction, in reading order. Tabs and closing spaces go with the paragraph.
        let mut runs: Vec<(Range<usize>, u8, f32)> = Vec::new();
        for i in range.clone() {
            let tab = self.is_tab(i);
            let level = if tab || i >= content { base } else { c[i].level };
            let gap = if i >= from && i < content { gap } else { 0.0 };
            match runs.last_mut() {
                Some((r, l, g)) if *l == level && *g == gap && !tab && !self.is_tab(r.start) => r.end = i + 1,
                _ => runs.push((i..i + 1, level, gap)),
            }
        }
        // Then in the order seen from left to right.
        let top = runs.iter().map(|r| r.1).max().unwrap_or(0);
        for level in (1..=top).rev() {
            let mut i = 0;
            while i < runs.len() {
                let mut e = i;
                while e < runs.len() && runs[e].1 >= level {
                    e += 1;
                }
                runs[i..e].reverse();
                i = e.max(i + 1);
            }
        }
        let left = if self.f.bidi { self.r.width - limit } else { x0 };
        let free = if gap != 0.0 { 0.0 } else { free };
        let start = left
            + match self.f.align {
                Align::Left => 0.0,
                Align::Right => free,
                Align::Center => free / 2.0,
                Align::Justify | Align::Distribute => {
                    if self.f.bidi {
                        free
                    } else {
                        0.0
                    }
                }
            };
        let mut x = start - if self.f.bidi { trailing } else { 0.0 };
        let mut items = Vec::with_capacity(runs.len());
        for (r, level, gap) in runs {
            let w: f32 = r.clone().map(|i| width_of(i) + if c[i].stretch && i + 1 < content { gap } else { 0.0 }).sum();
            let leader = fill.tabs.iter().find(|t| t.tab == r.start).and_then(|t| t.leader);
            items.push(Item { clusters: r, x, width: w, rtl: level % 2 == 1, gap, leader });
            x += w;
        }
        Piece { x: start, width: width + if gap != 0.0 { free_used(gap, slack) } else { 0.0 }, items }
    }

    /// Height of a line, its baseline and the part that must fit on the page.
    fn height(&self, r: Range<usize>, marked: bool) -> (f32, f32, f32) {
        let (mut up, mut down, mut tallest) = (0.0f32, 0.0f32, 0.0f32);
        // LH-16: next to letters, blanks and the mark at the end do not count, however large they are.
        let label = self.s.label;
        let letters = self.s.clusters[r.clone()].iter().zip(r.clone()).any(|(c, n)| c.kind == Kind::Text && n >= label);
        let mut seen = u16::MAX;
        let mut object = 0.0f32;
        // LH-18: a list label makes a line higher only above the text.
        for c in &self.s.clusters[r.start..label.clamp(r.start, r.end)] {
            up = up.max(self.s.looks[usize::from(c.look)].up);
        }
        for c in &self.s.clusters[label.clamp(r.start, r.end)..r.end] {
            if let Kind::Object(o) = c.kind
                && let Object::Drawing(d) = &self.s.objects[usize::from(o)]
            {
                object = object.max(d.size.1 + self.s.looks[usize::from(c.look)].format.raise);
                // FL-22: a line across the text is on a line as high as one of text.
                if d.across.is_none() {
                    continue;
                }
            }
            if (letters || marked) && matches!(c.kind, Kind::Tab | Kind::Space) {
                continue;
            }
            if c.look != seen {
                seen = c.look;
                let l = &self.s.looks[usize::from(c.look)];
                (up, down, tallest) = (up.max(l.up), down.max(l.down), tallest.max(l.up + l.down));
            }
        }
        if marked && !letters || r.is_empty() {
            let m = &self.s.mark;
            // A picture alone on its line leaves no room for the mark below it, but the space
            // between lines is still that of the mark.
            tallest = tallest.max(m.up + m.down);
            if object == 0.0 || seen != u16::MAX {
                (up, down) = (up.max(m.up), down.max(m.down));
            }
        }
        if object > 0.0 && self.r.mode >= 15 {
            tallest = tallest.max(self.object_text(r));
        }
        let up = up.max(object);
        let natural = up + down;
        match self.f.line {
            LineHeight::Exact(h) => (h, h * 0.8, h),
            LineHeight::AtLeast(h) => {
                let extra = (h - natural).max(0.0);
                (natural + extra, up + extra, natural + extra)
            }
            LineHeight::Multiple(m) => {
                let mut extra = (m - 1.0) * tallest;
                if let Some(pitch) = self.r.grid.filter(|p| *p > 0.0 && self.f.snap_to_grid) {
                    // LH-12: whole steps of the grid, with the text in the middle of them.
                    let steps = ((natural - 0.05) / pitch).ceil().max(1.0);
                    let grid = steps * pitch * m.max(1.0);
                    let above = (grid - natural) / 2.0;
                    return (grid, up + above, natural + above);
                }
                if extra < 0.0 {
                    extra = extra.max(-natural * 0.9);
                    return (natural + extra, up + extra, natural + extra);
                }
                (natural + extra, up, natural)
            }
        }
    }
}

impl Breaker<'_> {
    /// Height of the text that the pictures in a stretch of clusters are formatted as.
    fn object_text(&self, r: Range<usize>) -> f32 {
        let c = self.s.clusters[r].iter().filter(|c| matches!(c.kind, Kind::Object(_)));
        c.map(|c| &self.s.looks[usize::from(c.look)]).map(|l| l.up + l.down).fold(0.0, f32::max)
    }
}

fn free_used(gap: f32, slack: usize) -> f32 {
    gap * slack as f32
}

/// Something in the text that only shows when the writer asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Space,
    /// A space that holds two words together.
    FixedSpace,
    Tab,
    /// A place where a word may be broken.
    Hyphen,
    LineBreak,
    PageBreak,
    ColumnBreak,
    /// A place that something about the text is told at, as for the index. It has no room of its own.
    Mark,
    /// The end of the paragraph.
    Paragraph,
}

/// A sign with the room it has on its line.
#[derive(Clone, Copy, Debug)]
pub struct SignAt {
    pub sign: Sign,
    pub from: f32,
    pub to: f32,
    /// The size of the letters there.
    pub size: f32,
}

// --- Finding characters ------------------------------------------------------------------------

impl ParaBox {
    /// The paragraph broken anew from cluster `start` on, with lines where `room` finds a place for them.
    pub(crate) fn around(&self, r: Rules, start: usize, room: &mut Room) -> ParaBox {
        let (lines, height) = break_lines(&self.shaped, &self.format, r, start, Some(room));
        ParaBox {
            para: self.para.clone(),
            shaped: self.shaped.clone(),
            format: self.format.clone(),
            cell: self.cell.clone(),
            lines,
            width: r.width,
            height,
        }
    }

    /// The same empty paragraph without any height. Word gives some no room on the page, but the
    /// caret can still go there.
    pub fn flat(&self) -> ParaBox {
        let mark = &self.shaped.mark;
        let line = |l: &Line| Line { top: 0.0, height: 0.0, base: mark.up, need: 0.0, ..l.clone() };
        let mut format = (*self.format).clone();
        (format.borders, format.between, format.shade) = Default::default();
        ParaBox {
            para: self.para.clone(),
            shaped: self.shaped.clone(),
            format: Arc::new(format),
            cell: self.cell.clone(),
            lines: self.lines.iter().take(1).map(line).collect(),
            width: self.width,
            height: 0.0,
        }
    }

    /// The line that shows the caret before character `at`. At the end of a wrapped line the caret
    /// goes to the start of the next one, unless `end` asks for the line that was left.
    ///
    /// What does not show between two lines, such as the beginning of a link, goes with the next one.
    pub fn line_of(&self, at: u32, end: bool) -> usize {
        let n = self.lines.partition_point(|l| l.chars.start <= at).saturating_sub(1);
        let next = n + usize::from(self.lines.get(n + 1).is_some_and(|l| at >= self.shown_before(l)));
        let Some(l) = self.lines.get(next).filter(|_| end && next > 0) else { return next };
        if at <= l.chars.start && self.lines[next - 1].force.is_none() { next - 1 } else { next }
    }

    /// Where the text ends that shows before a line.
    fn shown_before(&self, l: &Line) -> u32 {
        let before = self.shaped.clusters[self.shaped.label.min(l.from)..l.from].iter().rfind(|c| c.len > 0);
        before.map_or(0, |c| c.at + u32::from(c.len))
    }

    /// Calls `f` with every cluster of an item, in reading order, and its left and right edge.
    pub fn each<'a>(&'a self, item: &Item, mut f: impl FnMut(&'a Cluster, f32, f32)) {
        let mut x = if item.rtl { item.x + item.width } else { item.x };
        let tab = item.clusters.len() == 1 && self.shaped.clusters[item.clusters.start].glyphs.is_empty();
        for i in item.clusters.clone() {
            let c = &self.shaped.clusters[i];
            let w = if tab { item.width } else { self.advance(item, i) };
            if item.rtl {
                f(c, x - w, x);
                x -= w;
            } else {
                f(c, x, x + w);
                x += w;
            }
        }
    }

    /// Where the text is marked for an index or for a table, or names another document for those.
    fn marks(&self) -> Vec<u32> {
        if !self.para.has_fields() {
            return vec![];
        }
        let fields = self.para.fields().into_iter().filter(|f| matches!(f.name().as_str(), "XE" | "TA" | "TC" | "RD"));
        fields.map(|f| f.range.start as u32).collect()
    }

    /// What is on a line without being seen, in reading order, with the marks and the end of the paragraph last.
    pub fn signs(&self, line: usize) -> Vec<SignAt> {
        let (l, s) = (&self.lines[line], &*self.shaped);
        let mut out = Vec::new();
        // Only the text itself knows which of its letters is such a space.
        let fixed: Vec<u32> = match self.para.text.contains('\u{A0}') {
            true => (0u32..).zip(self.para.text.chars()).filter(|(_, c)| *c == '\u{A0}').map(|(at, _)| at).collect(),
            false => vec![],
        };
        for item in l.pieces.iter().flat_map(|p| &p.items) {
            self.each(item, |c, from, to| {
                let sign = match c.kind {
                    Kind::Tab => Sign::Tab,
                    Kind::Object(o) if matches!(s.objects[usize::from(o)], Object::Align(..)) => Sign::Tab,
                    Kind::Space if c.len > 0 => Sign::Space,
                    Kind::SoftHyphen => Sign::Hyphen,
                    Kind::Break(Force::Line) => Sign::LineBreak,
                    Kind::Break(Force::Page) => Sign::PageBreak,
                    Kind::Break(Force::Column) => Sign::ColumnBreak,
                    Kind::Text if c.len > 0 && fixed.binary_search(&c.at).is_ok() => Sign::FixedSpace,
                    _ => return,
                };
                out.push(SignAt { sign, from, to, size: s.looks[usize::from(c.look)].size });
            });
        }
        for at in self.marks().into_iter().filter(|at| self.line_of(*at, false) == line) {
            let x = self.caret_x(line, at, false);
            if !out.iter().any(|s| s.sign == Sign::Mark && s.from == x) {
                out.push(SignAt { sign: Sign::Mark, from: x, to: x, size: s.mark.size });
            }
        }
        if line + 1 == self.lines.len() {
            let at = self.edges(line).1;
            out.push(SignAt { sign: Sign::Paragraph, from: at, to: at, size: s.mark.size });
        }
        out
    }

    /// The width a cluster takes inside an item, stretch included.
    pub fn advance(&self, item: &Item, i: usize) -> f32 {
        let c = &self.shaped.clusters[i];
        let shown = c.kind != Kind::SoftHyphen || i + 1 == item.clusters.end;
        (if shown { c.width } else { 0.0 }) + if c.stretch { item.gap } else { 0.0 }
    }

    /// Where the caret stands on `line` before character `at`, or with `end` after the one that comes before that.
    /// Those are two places where text begins to run the other way (RL-12). The paragraph itself counts as text
    /// around all of it.
    pub fn caret_x(&self, line: usize, at: u32, end: bool) -> f32 {
        let l = &self.lines[line];
        let (mut best, mut found): (Option<(u32, f32)>, Option<f32>) = (None, None);
        let mut after = (at == 0).then(|| self.edges(line).0);
        for item in l.pieces.iter().flat_map(|p| &p.items) {
            self.each(item, |c, a, z| {
                if c.len == 0 {
                    return;
                }
                let (from, to) = (c.at, c.at + u32::from(c.len));
                let (lead, trail) = if item.rtl { (z, a) } else { (a, z) };
                if (from..to).contains(&at) {
                    found = Some(lead + (trail - lead) * (at - from) as f32 / (to - from) as f32);
                }
                if to == at && !matches!(c.kind, Kind::Break(_)) {
                    after = Some(trail);
                }
                // Text that is not shown has no place; the caret goes to what follows.
                if from >= at && best.is_none_or(|(b, _)| from < b) {
                    best = Some((from, lead));
                }
            });
        }
        let before = found.or(best.map(|b| b.1));
        after.filter(|_| end).or(before).unwrap_or_else(|| self.edges(line).1)
    }

    /// From where to where the list label is with what follows it, when the line has one.
    pub fn label(&self, line: usize) -> Option<(f32, f32)> {
        let items = self.lines[line].pieces.iter().flat_map(|p| &p.items);
        let own = items.filter(|i| i.clusters.start < self.shaped.label);
        own.map(|i| (i.x, i.x + i.width)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Where the text of a line begins and where it ends, the way that the paragraph runs. What runs the other way begins
    /// and ends elsewhere.
    pub fn edges(&self, line: usize) -> (f32, f32) {
        let pieces = &self.lines[line].pieces;
        let items = pieces.iter().flat_map(|p| &p.items).filter(|i| i.clusters.start >= self.shaped.label);
        let all = items.map(|i| (i.x, i.x + i.width)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        let (left, right) = all.unwrap_or_else(|| match (self.label(line), pieces.first()) {
            (Some((left, right)), _) => {
                if self.format.bidi {
                    (left, left)
                } else {
                    (right, right)
                }
            }
            (None, Some(p)) => {
                if self.format.bidi {
                    (p.x + p.width, p.x + p.width)
                } else {
                    (p.x, p.x)
                }
            }
            (None, None) => (0.0, 0.0),
        });
        if self.format.bidi { (right, left) } else { (left, right) }
    }

    /// The character boundary on `line` nearest to `x`, and whether the caret belongs to what comes before it: at the
    /// end of a full line, and where text begins to run the other way.
    pub fn hit(&self, line: usize, x: f32) -> (u32, bool) {
        /// A boundary beside the point.
        struct Edge {
            far: f32,
            /// The point is on the character.
            on: bool,
            at: u32,
            /// The place is the end of the character before it.
            end: bool,
            x: f32,
        }
        let l = &self.lines[line];
        let mut best: Option<Edge> = None;
        // The first and the last character that show.
        let mut shown: Option<(u32, u32)> = None;
        for item in l.pieces.iter().flat_map(|p| &p.items) {
            self.each(item, |c, a, z| {
                if c.len == 0 || matches!(c.kind, Kind::Break(_)) {
                    return;
                }
                let (from, to) = shown.unwrap_or((c.at, c.at));
                shown = Some((from.min(c.at), to.max(c.at + u32::from(c.len))));
                let (lead, trail) = if item.rtl { (z, a) } else { (a, z) };
                for k in 0..=u32::from(c.len) {
                    let p = lead + (trail - lead) * k as f32 / f32::from(c.len);
                    let new = Edge {
                        far: (p - x).abs(),
                        on: (a..z).contains(&x),
                        at: c.at + k,
                        end: k == u32::from(c.len),
                        x: p,
                    };
                    // Two characters far apart in the text can meet on the line. Then the one below the point counts.
                    let nearer = |b: &Edge| new.far < b.far - 0.01 || (new.far < b.far + 0.01 && new.on && !b.on);
                    if best.as_ref().is_none_or(nearer) {
                        best = Some(new);
                    }
                }
            });
        }
        let last = line + 1 == self.lines.len();
        let (Some(best), Some((from, to))) = (best, shown) else { return (l.chars.start, false) };
        // Beside the text is before or after all of it, also when its first or last word runs the other way.
        let (start, stop) = self.edges(line);
        let back = |a: f32, b: f32| if self.format.bidi { a >= b } else { a <= b };
        let (at, end) = match x {
            _ if back(x, start) => (from, from == 0 && (self.caret_x(line, 0, false) - start).abs() > 0.05),
            _ if back(stop, x) => (to, false),
            _ => (best.at, best.end && (self.caret_x(line, best.at, false) - best.x).abs() > 0.05),
        };
        let at = at.clamp(l.chars.start, l.chars.end);
        (at, end || (at == l.chars.end && !last))
    }

    /// The stretches of `line` that show the characters of `range`, from left to right.
    pub fn spans(&self, line: usize, range: &Range<u32>) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        for item in self.lines[line].pieces.iter().flat_map(|p| &p.items) {
            self.each(item, |c, a, z| {
                let len = u32::from(c.len);
                let (from, to) = (range.start.max(c.at), range.end.min(c.at + len));
                if len == 0 || from >= to {
                    return;
                }
                let (lead, trail) = if item.rtl { (z, a) } else { (a, z) };
                let p = |k: u32| lead + (trail - lead) * (k - c.at) as f32 / len as f32;
                let (s, e) = (p(from).min(p(to)), p(from).max(p(to)));
                match out.last_mut() {
                    Some(o) if (o.1 - s).abs() < 0.05 => o.1 = e,
                    Some(o) if (o.0 - e).abs() < 0.05 => o.0 = s,
                    _ => out.push((s, e)),
                }
            });
        }
        out
    }
}
