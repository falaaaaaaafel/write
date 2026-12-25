//! Tells the pages to screen readers. They get the text in lines, each with its characters, and where
//! the caret is; and they can put the caret somewhere else. This is only made while one is listening.
use crate::desk::Desk;
use gpui::{
    A11ySubtreeBuilder, AnyElement, Bounds, Context, Div, ElementId, Pixels, Point, Role, Stateful, Window,
    accesskit::{self, Node, TextDirection, TextPosition, TextSelection},
    div,
    prelude::*,
    px,
};
use std::{cell::RefCell, hash::Hash, ops::Range, rc::Rc, sync::Arc};
use write_doc::{
    NoteKind, Pos, Selection,
    model::{IdMap, NodeId},
};
use write_layout::{Page, What};
use write_session::{Line, Session, Step, Told};

/// How many pages before and after the one with the caret are told. All of a long document would be
/// too much for every key that is pressed.
const NEAR: usize = 6;

/// No more of them are told once they have this many paragraphs, as pages with a table can have hundreds.
const MANY: usize = 600;

/// How many characters readers can count to in one piece.
const PIECE: usize = 255;

/// A line as it was told, or a piece of a very long one.
struct Run {
    node: accesskit::NodeId,
    para: NodeId,
    /// Whether the line begins with it.
    first: bool,
    /// Where the caret is before each of its characters.
    at: Vec<usize>,
}

/// What screen readers know of the pages.
#[derive(Default)]
pub struct Telling {
    pages: Range<usize>,
    runs: Vec<Run>,
    chosen: Option<TextSelection>,
}

impl Telling {
    /// The selection as it was told.
    pub fn chosen(&self) -> Option<TextSelection> {
        self.chosen
    }

    /// The pages to tell. They stay the same while the caret moves among them, as a screen reader takes
    /// everything that comes or goes for a change of the text.
    fn around(&mut self, page: usize, all: &[Arc<Page>]) -> Range<usize> {
        let count = all.len();
        let edge = |at: usize| at == 0 || at == count;
        let now = &self.pages;
        let inside = now.contains(&page)
            && (page > now.start || edge(now.start))
            && (page + 1 < now.end || edge(now.end))
            && now.end <= count;
        if !inside {
            let near = |n: usize| page.saturating_sub(n)..(page + n + 1).min(count);
            let paras = |p: &Arc<Page>| p.items.iter().filter(|i| matches!(i.what, What::Text { .. })).count();
            let few = |n: &usize| all[near(*n)].iter().map(paras).sum::<usize>() <= MANY;
            self.pages = near((1..=NEAR).take_while(few).last().unwrap_or(0));
        }
        self.pages.clone()
    }

    /// The character that the caret is before.
    fn place(&self, pos: Pos, ends_line: bool) -> Option<TextPosition> {
        let of = |r: &&Run| r.para == pos.para;
        let i = self.runs.iter().rposition(|r| of(&r) && r.at.first().is_some_and(|a| *a <= pos.at));
        let i = i.or_else(|| self.runs.iter().position(|r| of(&r)))?;
        let r = &self.runs[i];
        if ends_line && r.first && r.at[0] == pos.at && i > 0 && of(&&self.runs[i - 1]) {
            let before = &self.runs[i - 1];
            return Some(TextPosition { node: before.node, character_index: before.at.len() });
        }
        let n = r.at.partition_point(|a| *a <= pos.at).saturating_sub(1);
        Some(TextPosition { node: r.node, character_index: n })
    }

    /// The same for a place that may be on a page that is not told.
    fn place_or_edge(&self, pos: Pos, ends_line: bool, s: &Session) -> Option<TextPosition> {
        self.place(pos, ends_line).or_else(|| {
            let (first, last) = (self.runs.first()?, self.runs.last()?);
            let start = Pos { para: first.para, at: first.at[0] };
            let (a, _) = s.snapshot().ordered(Selection { anchor: pos, head: start })?;
            let before = a == pos;
            let (r, character_index) = if before { (first, 0) } else { (last, last.at.len() - 1) };
            Some(TextPosition { node: r.node, character_index })
        })
    }

    fn pos(&self, p: TextPosition) -> Option<(Pos, bool)> {
        let i = self.runs.iter().position(|r| r.node == p.node)?;
        let r = &self.runs[i];
        let at = |r: &Run, n: usize| Pos { para: r.para, at: r.at[n] };
        if p.character_index < r.at.len() {
            return Some((at(r, p.character_index), false));
        }
        // After the last character: the end of the paragraph, or of a line that is full.
        match self.runs.get(i + 1).filter(|n| n.para == r.para) {
            Some(next) => Some((at(next, 0), next.first)),
            None => Some((at(r, r.at.len() - 1), false)),
        }
    }
}

/// A line of text with everything that AccessKit asks for.
fn run(line: &Line, origin: Point<Pixels>, zoom: f32, pixels: f32) -> Node {
    let mut node = Node::new(Role::TextRun);
    let (x, y) = (f32::from(origin.x), f32::from(origin.y));
    let edge = |v: f32| f64::from(v * pixels);
    node.set_bounds(accesskit::Rect {
        x0: edge(x),
        y0: edge(y),
        x1: edge(x + line.rect.w * zoom),
        y1: edge(y + line.rect.h * zoom),
    });
    let steps = &line.steps;
    let long = |text: &str| u8::try_from(text.len()).unwrap_or(u8::MAX);
    node.set_character_lengths(steps.iter().map(|s| long(&s.text)).collect::<Vec<_>>());
    node.set_value(steps.iter().map(|s| &*s.text).collect::<String>());
    let words = steps.iter().enumerate().filter(|(_, s)| s.word).filter_map(|(i, _)| u8::try_from(i).ok());
    node.set_word_starts(words.collect::<Vec<_>>());
    node.set_text_direction(if line.rtl { TextDirection::RightToLeft } else { TextDirection::LeftToRight });
    // Lines with both directions have no single one to count in.
    let from = |x: f32, width: f32| if line.rtl { line.rect.w - x - width } else { x };
    let places: Vec<f32> = steps.iter().map(|s| from(s.x, s.width) * zoom * pixels).collect();
    if places.is_sorted() {
        node.set_character_positions(places);
        node.set_character_widths(steps.iter().map(|s| s.width * zoom * pixels).collect::<Vec<_>>());
    }
    node
}

/// A line, or the pieces of one that is too long to count through.
fn pieces(line: Line) -> Vec<Line> {
    if line.steps.len() <= PIECE {
        return vec![line];
    }
    let piece = |steps: &[Step]| {
        let left = steps.iter().map(|s| s.x).fold(f32::MAX, f32::min);
        let right = steps.iter().map(|s| s.x + s.width).fold(left, f32::max);
        let steps = steps.iter().map(|s| Step { x: s.x - left, ..s.clone() }).collect();
        let rect = write_layout::Rect { x: line.rect.x + left, w: right - left, ..line.rect };
        Line { steps, rect, ..line }
    };
    line.steps.chunks(PIECE).map(piece).collect()
}

/// Words that stand for one character may be 255 bytes long at most.
fn shorten(t: &mut Told) {
    for s in t.lines.iter_mut().flat_map(|l| &mut l.steps).filter(|s| s.text.len() > 255) {
        let end = (0..=252).rev().find(|n| s.text.is_char_boundary(*n)).unwrap_or(0);
        s.text.truncate(end);
        s.text.push('…');
    }
}

/// What is alike and comes one after the other, together.
fn together<T, K: PartialEq>(all: Vec<T>, key: impl Fn(&T) -> K) -> Vec<Vec<T>> {
    let mut out: Vec<Vec<T>> = Vec::new();
    for t in all {
        match out.last_mut().filter(|l| key(&l[0]) == key(&t)) {
            Some(l) => l.push(t),
            None => out.push(vec![t]),
        }
    }
    out
}

/// Something that does not show has a place all the same.
fn placed(d: Stateful<Div>, area: Bounds<Pixels>) -> Stateful<Div> {
    let least = |v: Pixels| v.max(px(1.0));
    d.absolute().left(area.left()).top(area.top()).w(least(area.size.width)).h(least(area.size.height))
}

impl Desk {
    pub fn telling(&self) -> std::cell::Ref<'_, Telling> {
        self.telling.borrow()
    }

    /// Every paragraph near the caret, as something that is there but does not show.
    pub(crate) fn for_readers(&self, w: &Window) -> Vec<AnyElement> {
        if !w.is_a11y_active() {
            return vec![];
        }
        let session = self.session().borrow();
        let count = session.layout().pages.len();
        let page = session.caret().map_or(0, |c| c.page);
        let near = self.telling.borrow_mut().around(page, &session.layout().pages);
        let seen = self.seen();
        let pages = (0..count).filter(move |p| near.contains(p) || seen.contains(p));
        let (told, chosen) = (session.told(pages), session.marked().cells);
        self.telling.borrow_mut().runs.clear();
        let (origin, pixels) = (self.origin(), w.scale_factor());
        let one = |t: Told, base: Point<Pixels>| self.paragraph(t, base, origin, pixels);
        let mut out = Vec::new();
        for part in together(told, |t| t.note.clone()) {
            let Some(note) = part[0].note.clone() else {
                out.extend(self.nested(part, 0, Point::default(), &chosen, &one));
                continue;
            };
            let (area, name) = (self.area(&part), if note.kind == NoteKind::Foot { "Footnote" } else { "Endnote" });
            let whole = placed(div().id(ElementId::NamedInteger("note".into(), hash(&note))), area);
            // Readers know no endnotes: what the library has for those is an item of a list for them.
            let whole = whole.role(Role::DocFootnote).aria_label(name);
            out.push(whole.children(self.nested(part, 0, area.origin, &chosen, &one)).into_any_element());
        }
        out
    }

    /// Where all of this is on the desk.
    fn area(&self, told: &[Told]) -> Bounds<Pixels> {
        let lines = told.iter().flat_map(|t| &t.lines).map(|l| self.on_desk(l.page, l.rect));
        lines.reduce(|a, b| a.union(&b)).unwrap_or_default()
    }

    /// Paragraphs, and tables with their rows and cells and what is in those, inside of something that
    /// begins at `base`.
    fn nested(
        &self,
        told: Vec<Told>,
        depth: usize,
        base: Point<Pixels>,
        chosen: &IdMap<()>,
        one: &dyn Fn(Told, Point<Pixels>) -> AnyElement,
    ) -> Vec<AnyElement> {
        let cell = |t: &Told| t.cells.get(depth).cloned();
        let part = |name: &'static str, id: u64, role: Role, told: &[Told], base: Point<Pixels>| {
            let area = self.area(told);
            (placed(div().id(ElementId::NamedInteger(name.into(), id)).role(role), area - base), area.origin)
        };
        let mut out = Vec::new();
        for table in together(told, |t| cell(t).map(|c| c.table)) {
            let Some(c) = cell(&table[0]) else {
                out.extend(table.into_iter().map(|t| one(t, base)));
                continue;
            };
            let (whole, base) = part("table", hash(&c.table), Role::Table, &table, base);
            let rows = together(table, |t| cell(t).map(|c| c.rows.start)).into_iter().map(|row| {
                let nth = row[0].cells[depth].rows.start;
                let (whole, base) = part("row", nth as u64, Role::Row, &row, base);
                let cells = together(row, |t| cell(t).map(|c| c.id)).into_iter().map(|inside| {
                    let c = inside[0].cells[depth].clone();
                    let role = if c.header { Role::ColumnHeader } else { Role::Cell };
                    let (whole, base) = part("cell", hash(&c.id), role, &inside, base);
                    let whole = whole.aria_row_index(c.rows.start).aria_column_index(c.columns.start);
                    let whole = whole.aria_selected(chosen.contains_key(&c.id));
                    whole.children(self.nested(inside, depth + 1, base, chosen, one))
                });
                whole.aria_row_index(nth).children(cells)
            });
            let whole = whole.aria_row_count(c.size.0).aria_column_count(c.size.1);
            out.push(whole.children(rows).into_any_element());
        }
        out
    }

    fn paragraph(&self, mut t: Told, base: Point<Pixels>, desk: Point<Pixels>, pixels: f32) -> AnyElement {
        shorten(&mut t);
        let zoom = self.factor();
        let at = |page: usize, r: write_layout::Rect| self.on_desk(page, r);
        let whole = self.area(std::slice::from_ref(&t)) - base;
        let (telling, para) = (self.telling.clone(), t.para);
        let heading = t.heading.map(|level| {
            let name: String = t.lines.iter().flat_map(|l| &l.steps).map(|s| &*s.text).collect();
            (level + 1, name.trim_end().to_string())
        });
        let session = self.session().borrow();
        let wrong = session.snapshot().para(para).map(|p| (p, self.marks(para))).filter(|w| !w.1.is_empty());
        let wrong = wrong.map(|(p, marks)| {
            let words: Vec<_> = marks.into_iter().map(|r| p.plain_in(r).to_string()).collect();
            format!("Marked for spelling: {}", words.join(", "))
        });
        let pictures: Vec<_> = t.drawings.into_iter().map(|d| (d.alt, at(d.page, d.rect) + desk)).collect();
        let place = |(n, l): (usize, Line)| (desk + at(l.page, l.rect).origin, n, l);
        let lines = t.lines.into_iter().flat_map(|l| pieces(l).into_iter().enumerate());
        let lines: Vec<(Point<Pixels>, usize, Line)> = lines.map(place).collect();
        placed(div().id(ElementId::NamedInteger("para".into(), hash(&para))), whole)
            .role(if heading.is_some() { Role::Heading } else { Role::Paragraph })
            .when_some(heading, |d, (level, name)| d.aria_level(level).aria_label(name))
            .when_some(wrong, |d, wrong| d.aria_description(wrong))
            .a11y_synthetic_children(move |b: &mut A11ySubtreeBuilder| {
                let mut telling = telling.borrow_mut();
                for (i, (origin, n, line)) in lines.iter().enumerate() {
                    let mut node = run(line, *origin, zoom, pixels);
                    let id = |n: usize| b.synthetic_node_id(("line", line.nth, n));
                    if *n > 0 {
                        node.set_previous_on_line(id(n - 1));
                    }
                    if lines.get(i + 1).is_some_and(|l| l.1 > 0) {
                        node.set_next_on_line(id(n + 1));
                    }
                    let me = id(*n);
                    if b.push_child(me, node) {
                        let at = line.steps.iter().map(|s| s.at).collect();
                        telling.runs.push(Run { node: me, para, first: *n == 0, at });
                    }
                }
                for (i, (alt, place)) in pictures.iter().enumerate() {
                    let mut node = Node::new(Role::Image);
                    node.set_label(if alt.is_empty() { "Picture".to_string() } else { alt.clone() });
                    let edge = |v: Pixels| f64::from(f32::from(v) * pixels);
                    node.set_bounds(accesskit::Rect {
                        x0: edge(place.left()),
                        y0: edge(place.top()),
                        x1: edge(place.right()),
                        y1: edge(place.bottom()),
                    });
                    b.push_child(b.synthetic_node_id(("picture", i)), node);
                }
            })
            .into_any_element()
    }

    /// Tells where the caret is and what is selected, once all lines are told.
    pub(crate) fn tell_selection(&self) -> impl FnOnce(&mut A11ySubtreeBuilder) + 'static {
        let (telling, session): (Rc<RefCell<Telling>>, _) = (self.telling.clone(), self.session().clone());
        move |b| {
            let mut t = telling.borrow_mut();
            let s = session.borrow();
            let (now, ends) = (s.selection(), s.ends_line());
            let place = |p: Pos, ends: bool| t.place_or_edge(p, ends, &s);
            let chosen = place(now.head, ends).and_then(|focus| {
                let anchor = if s.any_selected() { place(now.anchor, false)? } else { focus };
                Some(TextSelection { anchor, focus })
            });
            t.chosen = chosen;
            if let Some(c) = chosen {
                b.parent_node().set_text_selection(c);
            }
        }
    }

    /// Selects what a screen reader asks for, or puts the caret there.
    pub fn choose(&mut self, to: &TextSelection, cx: &mut Context<Self>) {
        let (anchor, head) = {
            let t = self.telling.borrow();
            let (Some(anchor), Some(head)) = (t.pos(to.anchor), t.pos(to.focus)) else { return };
            (anchor.0, head)
        };
        self.show(true, cx, |s| s.select_to(anchor, head.0, head.1));
    }
}

fn hash(id: &impl Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}
