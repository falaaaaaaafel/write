//! The dialog for an index: how its lines stand on the page.
use crate::{
    amount::Confirmed,
    desk::Desk,
    dialog::{Deed, Form},
    kit::{card, line, radio, segments, switch_line},
    references::leaders,
    runs,
    size::px,
    theme::on_page,
};
use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Window, div, prelude::*,
};
use write_doc::{
    Index,
    index::{IndexLine, IndexPlan},
};
use write_session::Session;

/// What stands above the entries of each letter: nothing, the letter, or a blank line.
const HEADINGS: [(&str, Option<&str>); 3] = [("Nothing", None), ("Letters", Some("A")), ("Blank Lines", Some(" "))];
const COLUMNS: [(&str, Option<usize>); 5] = [
    ("1 column", Some(1)),
    ("2 columns", Some(2)),
    ("3 columns", Some(3)),
    ("4 columns", Some(4)),
    ("As the text", None),
];
/// How many lines a column shows beforehand.
const SHOWN: usize = 8;

pub struct IndexForm {
    desk: Entity<Desk>,
    /// Whether it is about the index at the caret and not about a new one.
    change: bool,
    /// Whether it can have other columns than the text around it.
    columns: bool,
    now: Index,
    /// How it will begin.
    first: Vec<IndexLine>,
    focus: FocusHandle,
}

impl EventEmitter<Confirmed> for IndexForm {}

impl Focusable for IndexForm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Lines for an index that would have none yet.
fn samples(plan: &IndexPlan) -> Vec<IndexLine> {
    let page = plan.before_page.as_deref().unwrap_or(", ");
    let line = |level, text: String| IndexLine::plain(level, &text);
    let mut out = Vec::new();
    for (letter, name) in [("E", "Entry"), ("M", "Main entry")] {
        out.extend(plan.heading.as_ref().map(|h| line(0, h.replace('A', letter))));
        out.push(line(1, format!("{name}{page}1")));
    }
    match plan.run_in {
        true => out.push(line(1, format!("{}: Subentry{page}2", "Second entry"))),
        false => out.extend([line(2, format!("Subentry{page}2"))]),
    }
    out
}

impl IndexForm {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let (here, columns) = {
            let s = desk.read(cx).session().borrow();
            (s.index(), s.takes_columns())
        };
        let change = here.is_some();
        let usual = IndexPlan { columns: columns.then_some(2), ..IndexPlan::default() };
        let now = here.unwrap_or(Index { plan: usual, leader: None });
        let mut form = IndexForm { desk, change, columns, now, first: vec![], focus: cx.focus_handle() };
        form.look(cx);
        form
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let most = SHOWN * self.now.plan.columns.unwrap_or(1);
        self.first = self.desk.read(cx).session().borrow().index_lines(&self.now.plan, most);
        cx.notify();
    }

    fn turn(&mut self, change: impl FnOnce(&mut Index), cx: &mut Context<Self>) {
        change(&mut self.now);
        self.look(cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn sheet(&self) -> AnyElement {
        let t = on_page();
        let faint = self.first.is_empty();
        let own = if faint { samples(&self.now.plan) } else { vec![] };
        let lines = if faint { &own } else { &self.first };
        let columns = self.now.plan.columns.unwrap_or(1);
        let size = if columns > 2 { 9.0 } else { 11.0 };
        let each = lines.len().div_ceil(columns).max(1);
        let column = |part: &[IndexLine]| -> Div {
            div().flex_1().min_w_0().overflow_hidden().child(runs::index_lines(part, self.now.leader, size))
        };
        let mut parts: Vec<Div> = lines.chunks(each).map(column).collect();
        parts.resize_with(columns, || div().flex_1());
        let paper = runs::sheet(size).size_full().overflow_hidden().p(px(14.0)).flex().gap(px(18.0)).children(parts);
        let paper = paper.when(faint, |d| d.text_color(t.quiet));
        runs::preview("Preview of the index", lines, paper).into_any_element()
    }

    /// A line on which one of a few things is chosen.
    fn one_of<T: Copy + PartialEq + 'static>(
        &self,
        name: &'static str,
        all: &'static [(&'static str, T)],
        now: impl Fn(&Index, T) -> bool,
        take: fn(&mut Index, T),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let at = all.iter().position(|a| now(&self.now, a.1));
        let choices = all.iter().enumerate().map(|(i, (name, what))| {
            let what = *what;
            radio(name, at == Some(i))
                .h(px(26.0))
                .px(px(12.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(|x| take(x, what), cx)))
                .child(name.split(' ').next().filter(|n| n.parse::<u8>().is_ok()).unwrap_or(name))
        });
        let choices = segments(name, at, choices.collect(), w, cx).role(Role::RadioGroup);
        line(name, choices.aria_label(name)).into_any_element()
    }
}

impl Render for IndexForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let plan = &self.now.plan;
        let kinds: &[(&str, bool)] = &[("Indented", false), ("Run-in", true)];
        // One has as many columns as the text around it only if it was made so.
        let columns = if plan.columns.is_none() { &COLUMNS[..] } else { &COLUMNS[..4] };
        let (run_in, right) = (plan.run_in, plan.before_page.as_deref() == Some("\t"));
        let run = |x: &mut Index, on: bool| {
            x.plan.run_in = on;
            // Pages in the middle of a line cannot be at its right.
            if on && x.plan.before_page.as_deref() == Some("\t") {
                x.plan.before_page = None;
            }
        };
        let mut lines = vec![self.one_of("Subentries", kinds, |x, on| x.plan.run_in == on, run, w, cx)];
        if self.columns {
            let take = |x: &mut Index, n| x.plan.columns = n;
            lines.push(self.one_of("Columns", columns, |x, n| x.plan.columns == n, take, w, cx));
        }
        lines.push(self.one_of(
            "Between letters",
            &HEADINGS,
            |x, h| x.plan.heading.as_deref() == h,
            |x, h| x.plan.heading = h.map(String::from),
            w,
            cx,
        ));
        if !run_in {
            let right = switch_line("Page numbers at the right", "", Some(right));
            lines.push(
                right
                    .on_click(cx.listener(|f, _, _, cx| {
                        f.turn(
                            |x| {
                                let on = x.plan.before_page.as_deref() == Some("\t");
                                x.plan.before_page = (!on).then(|| "\t".into());
                            },
                            cx,
                        )
                    }))
                    .into_any_element(),
            );
        }
        if right && !run_in {
            lines.push(
                leaders(self.now.leader, |f: &mut Self, l, cx| f.turn(|x| x.leader = l, cx), w, cx).into_any_element(),
            );
        }
        div().track_focus(&self.focus).flex().flex_col().gap(px(12.0)).child(self.sheet()).child(card(None, lines))
    }
}

impl Form for Entity<IndexForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn verb(&self, cx: &App) -> &'static str {
        if self.read(cx).change { "Change" } else { "Insert" }
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let (change, x) = (f.change, f.now.clone());
        Ok(Some(Deed::change(move |s: &mut Session| if change { s.change_index(&x) } else { s.insert_index(&x) })))
    }
}
