//! All that can be said about columns: how many there are, how wide each one is and what is between them.
use crate::{
    amount::{Amount, Confirmed, Measure, Moved},
    dialog::{Deed, Form},
    kit::{card, line, pair, radio_tile, switch_line},
    reach::Reach,
    sections::{COLUMNS_APART, LOOKS, columns_like, same_columns, space_now},
    sheet::{Sheet, preview},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*,
};
use write_doc::{
    Binding, PageChange,
    page::{Columns, LEAST_COLUMN, MOST_COLUMNS, Widths, most_space},
};
use write_session::{Scope, Session};

pub struct ColumnForm {
    /// The page before anything is changed, and the width that there is for text.
    page: Sheet,
    /// The first column is on the right.
    from_right: bool,
    room: f32,
    was: Columns,
    now: Columns,
    count: Entity<Amount>,
    /// The width of each column and the space after it, one after the other. The last column has neither: it
    /// gets what is left. Columns of the same width have only one box for each.
    boxes: Vec<[Entity<Amount>; 2]>,
    measure: Measure,
    reach: Reach,
    _watch: Vec<Subscription>,
    /// What listens to the boxes of the columns, which come and go.
    heard: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for ColumnForm {}

impl Focusable for ColumnForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.count.focus_handle(cx)
    }
}

impl ColumnForm {
    pub fn new(s: &Session, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let section = s.section();
        let room = section.body().w;
        let all = section.columns.clone();
        let now = Columns {
            rule: section.rule,
            ..if section.even { Columns::even(all.len(), space_now(section)) } else { Columns::each(&all) }
        };
        let most = ((room + LEAST_COLUMN / 2.0) / (1.5 * LEAST_COLUMN)).floor().clamp(1.0, MOST_COLUMNS as f32);
        let count =
            cx.new(|cx| Amount::new("Number of columns", Measure::Count, (1.0, most), Some(all.len() as f32), w, cx));
        // With some text selected, that is what the columns are meant for.
        let mut of = [Scope::Sections, Scope::Selection, Scope::Onward, Scope::Document];
        if s.any_selected() {
            of.swap(0, 1);
        }
        let reach = Reach::new(s, &of, w, cx);
        let mut watch = vec![
            cx.subscribe(&count, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.observe_in(&count, w, |f, _, w, cx| f.counted(w, cx)),
        ];
        watch.extend(reach.watch(cx));
        let mut form = ColumnForm {
            page: Sheet::of(section),
            from_right: section.bidi,
            room,
            was: now.clone(),
            now,
            count,
            boxes: vec![],
            measure,
            reach,
            _watch: watch,
            heard: vec![],
        };
        form.make_boxes(w, cx);
        form
    }

    fn all(&self) -> Vec<(f32, f32)> {
        self.now.widths.over(self.room)
    }

    /// The page with the direction as it is now. The binding goes along, unless it is at the top.
    fn sheet(&self) -> Sheet {
        let turned = self.from_right != self.page.from_right && self.page.binding != Binding::Top;
        let side = if self.from_right { Binding::Right } else { Binding::Left };
        let binding = if turned { side } else { self.page.binding };
        Sheet { from_right: self.from_right, binding, ..self.page.clone() }
    }

    fn is_even(&self) -> bool {
        matches!(self.now.widths, Widths::Even(..))
    }

    /// Makes the boxes anew for the columns that there are.
    fn make_boxes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let all = self.all();
        let (even, measure, most) = (self.is_even(), self.measure, most_space(self.room, all.len()));
        let shown = if all.len() < 2 {
            0
        } else if even {
            1
        } else {
            all.len() - 1
        };
        self.heard.clear();
        self.boxes.clear();
        for (i, (wide, space)) in all.into_iter().take(shown).enumerate() {
            let name = |what: &str| if even { what.into() } else { format!("{what} {}", i + 1) };
            let mut amount =
                |name: String, range, value| cx.new(|cx| Amount::new(name, measure, range, Some(value), w, cx));
            let pair = [
                amount(name("Width"), (LEAST_COLUMN, self.room), wide),
                amount(name("Spacing"), (0.0, if even { most } else { self.room }), space),
            ];
            for (n, a) in pair.iter().enumerate() {
                self.heard.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
                self.heard.push(cx.subscribe(a, move |f, _, _: &Moved, cx| f.measured(i, n == 1, cx)));
            }
            self.boxes.push(pair);
        }
        cx.notify();
    }

    fn put(&mut self, widths: Widths, w: &mut Window, cx: &mut Context<Self>) {
        self.now.widths = widths;
        let n = self.all().len() as f32;
        self.count.update(cx, |c, cx| {
            if c.value(cx) != Some(n) {
                c.offer(Measure::Count, n, cx);
            }
        });
        self.make_boxes(w, cx);
    }

    /// Another number was given.
    fn counted(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(n) = self.count.read(cx).value(cx).map(|n| n as usize) else { return };
        let all = self.all();
        if n == all.len() || n == 0 {
            return;
        }
        let space = if all.len() > 1 { all[0].1 } else { COLUMNS_APART };
        let even = Widths::Even(n, space.min(most_space(self.room, n)));
        self.put(if self.is_even() { even } else { Widths::Each(even.over(self.room)) }, w, cx);
    }

    /// Another width or space was given: the other one, or the last column, takes up what that leaves.
    fn measured(&mut self, i: usize, spaced: bool, cx: &mut Context<Self>) {
        let Some(pair) = self.boxes.get(i).cloned() else { return };
        let Some(v) = pair[usize::from(spaced)].read(cx).value(cx) else { return cx.notify() };
        match &mut self.now.widths {
            Widths::Even(n, space) => {
                let between = (*n as f32 - 1.0).max(1.0);
                *space = if spaced { v } else { ((self.room - v * *n as f32) / between).max(0.0) };
                let (wide, space) = ((self.room - *space * between) / *n as f32, *space);
                let other = if spaced { wide } else { space };
                pair[usize::from(!spaced)].update(cx, |a, cx| a.offer(a.measure(), other, cx));
            }
            Widths::Each(all) => {
                *(if spaced { &mut all[i].1 } else { &mut all[i].0 }) = v;
                let last = all.len() - 1;
                all[last].0 = self.room - all[..last].iter().map(|c| c.0 + c.1).sum::<f32>();
            }
        }
        cx.notify();
    }

    /// The columns as the boxes have them now, or what is wrong with those.
    fn given(&self, cx: &App) -> Result<Columns, SharedString> {
        self.count.read(cx).given(cx)?;
        let mut out = self.now.clone();
        for (i, pair) in self.boxes.iter().enumerate() {
            let [wide, space] = [pair[0].read(cx).given(cx)?, pair[1].read(cx).given(cx)?];
            // Numbers are rounded in the boxes, so what was not touched stays as it is.
            let other = |a: f32, b: f32| (a - b).abs() > 0.3;
            match &mut out.widths {
                Widths::Even(_, s) if other(*s, space) => *s = space,
                Widths::Each(all) if i + 1 < all.len() && (other(all[i].0, wide) || other(all[i].1, space)) => {
                    all[i] = (wide, space);
                    let last = all.len() - 1;
                    all[last].0 = self.room - all[..last].iter().map(|c| c.0 + c.1).sum::<f32>();
                }
                _ => {}
            }
        }
        let all = out.widths.over(self.room);
        if all.len() > 1 && all.iter().any(|c| c.0 < LEAST_COLUMN - 0.1) {
            let least = self.measure.write(LEAST_COLUMN);
            let way = if self.is_even() { "Use fewer columns or less space" } else { "Make another one narrower" };
            return Err(format!("Each column must be at least {least} wide. {way}.").into());
        }
        Ok(out)
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn looks(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.all();
        let space = if now.len() > 1 { now[0].1 } else { COLUMNS_APART };
        let looks = LOOKS.into_iter().enumerate().map(|(n, name)| {
            let look = columns_like(n, self.room, space, self.from_right);
            let all = look.widths.over(self.room);
            let on = same_columns(&all, &now);
            let sheet = Sheet { columns: all, rule: self.now.rule && n > 0, ..self.sheet() };
            radio_tile(name, on, sheet.picture(44.0, 50.0))
                .gap(px(6.0))
                .py(px(8.0))
                .on_click(cx.listener(move |f, _, w, cx| f.put(look.widths.clone(), w, cx)))
        });
        div()
            .id("column-looks")
            .role(Role::RadioGroup)
            .aria_label("Columns")
            .p(px(7.0))
            .flex()
            .gap(px(4.0))
            .children(looks)
            .into_any_element()
    }

    fn widths(&self) -> Vec<AnyElement> {
        let held = |name: SharedString, a: &Entity<Amount>| line(name, div().w(px(98.0)).flex_none().child(a.clone()));
        let even = self.is_even();
        let mut rows: Vec<_> = self
            .boxes
            .iter()
            .enumerate()
            .map(|(i, [wide, space])| {
                let name = if even { "Width".into() } else { format!("Column {}", i + 1) };
                pair(held(name.into(), wide), held("Spacing".into(), space)).into_any_element()
            })
            .collect();
        if let (false, Some(last)) = (even, self.all().last()) {
            let rest = div()
                .pr(px(9.0))
                .text_color(theme().quiet)
                .child(format!("{}, what is left", self.measure.write(last.0)));
            rows.push(line(format!("Column {}", self.boxes.len() + 1), rest).into_any_element());
        }
        rows
    }
}

impl Render for ColumnForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex().flex_col().gap(px(14.0));
        let several = self.all().len() > 1;
        let count = line("Number of columns", div().w(px(84.0)).flex_none().child(self.count.clone()));
        let mut about = vec![self.looks(cx), count.into_any_element()];
        if several {
            let rule = switch_line("Line between", "", Some(self.now.rule)).on_click(cx.listener(|f, _, _, cx| {
                f.now.rule = !f.now.rule;
                cx.notify();
            }));
            about.push(rule.into_any_element());
            let more = "The first column is on the right.";
            let way = switch_line("Right to left", more, Some(self.from_right)).on_click(cx.listener(|f, _, _, cx| {
                f.from_right = !f.from_right;
                cx.notify();
            }));
            about.push(way.into_any_element());
        }
        let mut rows = Vec::new();
        if several {
            let even = self.is_even();
            let equal = switch_line("Equal width", "", Some(even)).on_click(cx.listener(move |f, _, w, cx| {
                let all = f.all();
                let to = if even {
                    Widths::Each(all)
                } else {
                    Widths::Even(all.len(), all[0].1.min(most_space(f.room, all.len())))
                };
                f.put(to, w, cx);
            }));
            rows.push(equal.into_any_element());
            rows.extend(self.widths());
        }
        let sheet = Sheet { columns: self.all(), rule: self.now.rule && several, ..self.sheet() };
        div()
            .h_full()
            .flex()
            .gap(px(16.0))
            .child(
                column()
                    .id("column-boxes")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(card(None, about))
                    .children((!rows.is_empty()).then(|| card(None, rows))),
            )
            .child(column().w(px(184.0)).flex_none().child(preview(&[sheet])).children(self.reach.view()))
    }
}

impl Form for Entity<ColumnForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (680.0, Some(420.0))
    }
    fn scrolls(&self) -> bool {
        true
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let (columns, scope) = (f.given(cx)?, f.reach.scope(cx));
        // The same for more than was looked at is still a change.
        let turned = f.from_right != f.page.from_right;
        let same = columns == f.was && !turned && scope != Scope::Document;
        let mut changes = vec![PageChange::Columns(columns.made_for(f.room))];
        changes.extend(turned.then_some(PageChange::FromRight(f.from_right)));
        Ok((!same).then(|| Deed::change(move |s| s.change_pages(scope, &changes))))
    }
}
