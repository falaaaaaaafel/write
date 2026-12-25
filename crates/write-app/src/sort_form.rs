//! Asks in what order paragraphs or the rows of a table are to stand.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    kit::{card, icon, line, pair, radio, segments, switch_line},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, Render,
    Role, SharedString, Subscription, Window, div, prelude::*,
};
use write_session::{Sort, SortAs, SortKey, Sortable};

/// What the boxes of one thing that decides are called.
struct Names {
    by: &'static str,
    kind: &'static str,
    /// The two ways that it can go.
    ways: [&'static str; 2],
}

const NAMES: [Names; 3] = [
    Names { by: "Sort by", kind: "Sort by type", ways: ["Sort by: ascending", "Sort by: descending"] },
    Names { by: "Then by", kind: "Then by type", ways: ["Then by: ascending", "Then by: descending"] },
    Names { by: "And then by", kind: "And then by type", ways: ["And then by: ascending", "And then by: descending"] },
];
const KINDS: [(&str, SortAs); 3] = [("Text", SortAs::Text), ("Number", SortAs::Number), ("Date", SortAs::Date)];
const SIGNS: [(&str, char); 3] = [("Tabs", '\t'), ("Commas", ','), ("Semicolons", ';')];
const NONE: &str = "None";
/// All of a paragraph.
const WHOLE: &str = "Paragraphs";
/// The most letters of the name of a column, and how many rows the sheet shows.
const LONG: usize = 28;
const ROWS: usize = 5;

/// One of the things that decide.
struct Level {
    by: Entity<Combo>,
    kind: Entity<Combo>,
    down: bool,
}

pub struct SortForm {
    desk: Entity<Desk>,
    there: Sortable,
    levels: Vec<Level>,
    header: bool,
    exact: bool,
    between: char,
    /// How it will begin.
    first: Vec<Vec<String>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for SortForm {}

impl Focusable for SortForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let first = &self.levels[0];
        if self.several() { first.by.focus_handle(cx) } else { first.kind.focus_handle(cx) }
    }
}

impl SortForm {
    pub fn new(desk: Entity<Desk>, there: Sortable, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut watch = Vec::new();
        let kinds = KINDS.map(|k| SharedString::from(k.0)).to_vec();
        let levels = NAMES.iter().enumerate().map(|(i, names)| {
            let by = cx.new(|cx| Combo::new(names.by, vec![], false, Leaving::Keeps, w, cx));
            let kind = cx.new(|cx| Combo::new(names.kind, kinds.clone(), false, Leaving::Keeps, w, cx));
            watch.push(cx.subscribe(&by, move |f: &mut Self, _, _: &Picked, cx| f.guess(i, cx)));
            watch.push(cx.subscribe(&kind, |f, _, _: &Picked, cx| f.look(cx)));
            for c in [&by, &kind] {
                watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
            }
            Level { by, kind, down: false }
        });
        let levels = levels.collect();
        let header = there.header;
        let mut form =
            SortForm { desk, there, levels, header, exact: false, between: '\t', first: vec![], _watch: watch };
        form.begin(cx);
        form
    }

    /// Whether there are several columns to go by.
    fn several(&self) -> bool {
        self.there.names.len() > 1
    }

    /// The columns by name.
    fn columns(&self) -> Vec<(SharedString, Option<usize>)> {
        let word = if self.there.table { "Column" } else { "Field" };
        let mut out: Vec<(SharedString, _)> = Vec::new();
        if !self.there.table {
            out.push((WHOLE.into(), None));
        }
        for (i, name) in self.there.names.iter().enumerate() {
            let name = name.trim();
            let mut short: String = name.chars().take(LONG).collect();
            if short.len() < name.len() {
                short.push('…');
            }
            let taken = |n: &str| n == NONE || out.iter().any(|o| o.0.eq_ignore_ascii_case(n));
            let name = match self.header && !name.is_empty() {
                true if taken(&short) => format!("{short} ({})", i + 1),
                true => short,
                false => format!("{word} {}", i + 1),
            };
            out.push((name.into(), Some(i)));
        }
        out
    }

    /// The column that a level goes by, if it counts.
    fn column(&self, level: usize, cx: &App) -> Option<Option<usize>> {
        let name = self.levels[level].by.read(cx).value(cx);
        self.columns().into_iter().find(|c| c.0 == name).map(|c| c.1)
    }

    /// Goes by the first column, or by all of a paragraph.
    fn begin(&mut self, cx: &mut Context<Self>) {
        let first = self.columns().first().and_then(|c| c.1);
        self.offer([Some(first), None, None], cx);
        self.guess(0, cx);
    }

    /// Offers the columns by the names that they have now, with these chosen.
    fn offer(&mut self, chosen: [Option<Option<usize>>; 3], cx: &mut Context<Self>) {
        let columns = self.columns();
        for (i, (level, chosen)) in self.levels.iter().zip(chosen).enumerate() {
            let none = (i > 0).then(|| SharedString::from(NONE));
            let names = none.into_iter().chain(columns.iter().map(|c| c.0.clone())).collect();
            let now = chosen.and_then(|c| columns.iter().find(|x| x.1 == c)).map_or(NONE.into(), |c| c.0.clone());
            level.by.update(cx, |c, cx| {
                c.offer(names, None);
                c.put(now, cx);
            });
        }
    }

    /// Reads a column as what it seems to have in it.
    fn guess(&mut self, level: usize, cx: &mut Context<Self>) {
        let kind = match self.column(level, cx) {
            Some(Some(i)) => self.there.kinds.get(i).copied(),
            Some(None) if !self.several() => self.there.kinds.first().copied(),
            _ => None,
        };
        let kind = kind.unwrap_or_default();
        let name = KINDS.iter().find(|k| k.1 == kind).map_or("", |k| k.0);
        self.levels[level].kind.update(cx, |c, cx| c.put(name.into(), cx));
        self.look(cx);
    }

    fn how(&self, cx: &App) -> Sort {
        let key = |(i, level): (usize, &Level)| {
            let kind = level.kind.read(cx).value(cx);
            let kind = KINDS.iter().find(|k| *k.0 == *kind).map_or(SortAs::Text, |k| k.1);
            Some(SortKey { column: self.column(i, cx)?, kind, down: level.down })
        };
        let keys = self.levels.iter().enumerate().filter_map(key).collect();
        Sort { keys, header: self.header, exact_case: self.exact, between: self.between }
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let how = self.how(cx);
        let mut all = self.desk.read(cx).session().borrow().in_order(&how).unwrap_or_default();
        all.truncate(ROWS);
        self.first = all;
        cx.notify();
    }

    fn turn_header(&mut self, cx: &mut Context<Self>) {
        let chosen = [0, 1, 2].map(|i| self.column(i, cx));
        self.header = !self.header;
        self.offer(chosen, cx);
        self.look(cx);
    }

    /// Takes the paragraphs apart at another sign.
    fn part(&mut self, sign: char, cx: &mut Context<Self>) {
        self.between = sign;
        if let Ok(there) = self.desk.read(cx).session().borrow().sortable(sign) {
            self.there = there;
        }
        self.begin(cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn level(&self, i: usize, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (t, level, names) = (theme(), &self.levels[i], &NAMES[i]);
        let ways = [("sort-ascending", false), ("sort-descending", true)].map(|(image, down)| {
            let on = level.down == down;
            radio(names.ways[usize::from(down)], on)
                .w(px(38.0))
                .h(px(26.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.levels[i].down = down;
                    f.look(cx);
                }))
                .child(icon(image, 17.0, if on { t.accent } else { t.text }))
        });
        let ways = segments(names.ways[0], Some(usize::from(level.down)), ways.into(), w, cx)
            .role(Role::RadioGroup)
            .aria_label("Direction");
        let boxes = div().flex().items_center().gap(px(8.0));
        let boxes = boxes.when(self.several(), |d| d.child(div().w(px(176.0)).child(level.by.clone())));
        let on = self.column(i, cx).is_some();
        // What has no use for now leaves its place empty, so that nothing moves.
        let rest = div().w(px(196.0)).flex().items_center().justify_end().gap(px(8.0));
        let rest = rest.when(on, |d| d.child(div().w(px(104.0)).child(level.kind.clone())).child(ways));
        line(names.by, boxes.child(rest)).into_any_element()
    }

    /// The first of them in their new order.
    fn sheet(&self, cx: &App) -> AnyElement {
        let t = theme();
        // The column that decides is always in sight.
        let first = self.column(0, cx).flatten().unwrap_or(0);
        let seen = [0, 1, 2, first.max(3)];
        let rows = self.first.iter().enumerate().map(|(i, columns)| {
            let head = i == 0 && (self.header || self.there.fixed);
            let cells = seen.iter().filter_map(|i| columns.get(*i));
            let cells = cells.map(|c| div().flex_1().min_w_0().truncate().child(c.trim().to_string()));
            div()
                .flex()
                .gap(px(12.0))
                .h(px(26.0))
                .px(px(14.0))
                .items_center()
                .whitespace_nowrap()
                .when(head, |d| d.font_weight(FontWeight::SEMIBOLD).border_b_1().border_color(t.line))
                .when(!head, |d| d.text_color(t.quiet))
                .children(cells)
        });
        let of = if self.there.table { "rows" } else { "paragraphs" };
        let more = self.there.count.saturating_sub(self.first.len());
        let more = (more > 0).then(|| {
            div()
                .px(px(14.0))
                .h(px(22.0))
                .text_size(px(12.0))
                .text_color(t.quiet)
                .child(format!("and {more} more {of}"))
        });
        let name = "Preview of the order";
        let sheet = div().id(name).role(Role::Group).aria_label(name).debug_selector(|| name.to_string());
        sheet
            .min_h(px(ROWS as f32 * 26.0 + 36.0))
            .py(px(7.0))
            .rounded(px(16.0))
            .bg(t.surface)
            .overflow_hidden()
            .children(rows)
            .children(more)
            .into_any_element()
    }
}

impl Render for SortForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = if self.several() { 3 } else { 1 };
        let levels = (0..count).map(|i| self.level(i, w, cx)).collect();
        let fixed = self.there.fixed;
        let header = switch_line("Header row", "", Some(self.header || fixed));
        let header = if fixed { header } else { header.on_click(cx.listener(|f, _, _, cx| f.turn_header(cx))) };
        let exact = switch_line("Match case", "", Some(self.exact)).on_click(cx.listener(|f, _, _, cx| {
            f.exact = !f.exact;
            f.look(cx);
        }));
        let mut others = vec![pair(header, exact).into_any_element()];
        if !self.there.table {
            let at = SIGNS.iter().position(|s| s.1 == self.between);
            let signs = SIGNS.map(|(name, sign)| {
                radio(name, self.between == sign)
                    .h(px(26.0))
                    .px(px(12.0))
                    .on_click(cx.listener(move |f, _, _, cx| f.part(sign, cx)))
                    .child(name)
            });
            let signs = segments("sort-signs", at, signs.into(), w, cx).role(Role::RadioGroup);
            others
                .push(line("Fields are separated by", signs.aria_label("Fields are separated by")).into_any_element());
        }
        div().flex().flex_col().gap(px(12.0)).child(self.sheet(cx)).child(card(None, levels)).child(card(None, others))
    }
}

impl Form for Entity<SortForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Sort"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let how = self.read(cx).how(cx);
        Ok(Some(Deed::change(move |s| s.sort(&how))))
    }
}
