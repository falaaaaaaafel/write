//! Boxes for all that can be said about a paragraph. Dialogs for paragraphs and for styles show it.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    kit::{button, check, icon, labelled},
    theme::theme,
};
use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    Role, SharedString, Subscription, Toggled, Window, canvas, div, fill, point, prelude::*, px, size,
};
use write_doc::{
    ParaChange,
    format::{Align, LineHeight, ParaFormat, Tab, TabAlign},
};
use write_session::Look;

/// The parts of the form, of which one shows at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Spacing,
    Breaks,
    Tabs,
}

/// Something that is on or off: its name, what it means, and the change that sets it.
type Flag = (&'static str, &'static str, fn(&ParaFormat) -> bool, fn(bool) -> ParaChange);

/// The first one stands with the spacing and the others with the breaks.
const FLAGS: [Flag; 5] = [
    ("No space between paragraphs of the same style", "", |p| p.contextual, ParaChange::Contextual),
    ("Keep with next", "The paragraph stays on the page of the one after it.", |p| p.keep_next, ParaChange::KeepNext),
    ("Keep lines together", "All of its lines stay on one page.", |p| p.keep_lines, ParaChange::KeepLines),
    ("Page break before", "The paragraph begins a new page.", |p| p.page_break_before, ParaChange::PageBreakBefore),
    (
        "Widow/Orphan control",
        "A page never begins or ends with a lone line of the paragraph.",
        |p| p.widow_control,
        ParaChange::WidowControl,
    ),
];

const ALIGNS: [(&str, &str, Align); 4] = [
    ("text-align-left-duo", "Left aligned", Align::Left),
    ("text-align-center-duo", "Centered", Align::Center),
    ("text-align-right-duo", "Right aligned", Align::Right),
    ("text-align-justify-duo", "Justified", Align::Justify),
];

const FIRST: [&str; 3] = ["None", "First line", "Hanging"];
const LINES: [&str; 6] = ["Single", "1.5 lines", "Double", "At least", "Exactly", "Multiple"];
const TAB_ALIGNS: [(&str, TabAlign); 5] = [
    ("Left", TabAlign::Left),
    ("Center", TabAlign::Center),
    ("Right", TabAlign::Right),
    ("Decimal", TabAlign::Decimal),
    ("Bar", TabAlign::Bar),
];
const LEADERS: [(&str, Option<char>); 5] =
    [("None", None), ("Dots", Some('.')), ("Dashes", Some('-')), ("Line", Some('_')), ("Middle dots", Some('·'))];

/// What Word allows: 22 inches for places on a line, and as many points between lines.
const PLACE: (f32, f32) = (-1584.0, 1584.0);
const SPACE: (f32, f32) = (0.0, 1584.0);

pub struct ParaForm {
    part: Part,
    was: Was,
    align: Option<Align>,
    left: Entity<Amount>,
    right: Entity<Amount>,
    first: Entity<Combo>,
    by: Entity<Amount>,
    before: Entity<Amount>,
    after: Entity<Amount>,
    line: Entity<Combo>,
    at: Entity<Amount>,
    flags: [Option<bool>; FLAGS.len()],
    tabs: Vec<Tab>,
    tab_at: Entity<Amount>,
    tab_align: Entity<Combo>,
    tab_leader: Entity<Combo>,
    /// What to say about a tab stop that cannot be added.
    said: Option<SharedString>,
    _watch: Vec<Subscription>,
}

/// What there was when the form was opened. What differs among paragraphs is not known.
struct Was {
    align: Option<Align>,
    /// Where the lines after the first one begin.
    left: Option<f32>,
    /// How far the first line goes in, or out.
    first: Option<f32>,
    line: Option<LineHeight>,
    flags: [Option<bool>; FLAGS.len()],
    tabs: Option<Vec<Tab>>,
}

impl EventEmitter<Confirmed> for ParaForm {}

impl Focusable for ParaForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.left.focus_handle(cx)
    }
}

/// How a line height is called, and the number that goes with the name.
fn line_name(line: LineHeight) -> (&'static str, Option<(Measure, f32)>) {
    match line {
        LineHeight::Multiple(n) => {
            let known = [1.0, 1.5, 2.0].iter().position(|k| (k - n).abs() < 0.003);
            known.map_or(("Multiple", Some((Measure::Lines, n))), |i| (LINES[i], None))
        }
        LineHeight::AtLeast(n) => ("At least", Some((Measure::Points, n))),
        LineHeight::Exact(n) => ("Exactly", Some((Measure::Points, n))),
    }
}

fn first_name(first: f32) -> &'static str {
    if first.abs() < 0.03 {
        "None"
    } else if first > 0.0 {
        "First line"
    } else {
        "Hanging"
    }
}

impl ParaForm {
    pub fn new(look: &Look, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let was = Was {
            align: look.para(|p| p.align),
            left: look.para(|p| p.left),
            first: look.para(|p| p.first),
            line: look.para(|p| p.line),
            flags: FLAGS.map(|f| look.para(f.2)),
            tabs: look.para(|p| p.tabs.clone()),
        };
        // Word tells where the paragraph begins, which is where a hanging first line does.
        let left = look.para(|p| p.left + p.first.min(0.0));
        let (line, at) = was.line.map_or(("", None), line_name);
        let (unit, at) = at.map_or((Measure::Points, None), |(m, n)| (m, Some(n)));
        let mut amount = |name, m, range, value: Option<f32>| cx.new(|cx| Amount::new(name, m, range, value, w, cx));
        let left = amount("Left", measure, PLACE, left);
        let right = amount("Right", measure, PLACE, look.para(|p| p.right));
        let by = amount("By", measure, SPACE, was.first.map(f32::abs).filter(|f| *f >= 0.03));
        let before = amount("Before", Measure::Points, SPACE, look.para(|p| p.before));
        let after = amount("After", Measure::Points, SPACE, look.para(|p| p.after));
        let at = amount("At", unit, range_of(unit), at);
        let tab_at = amount("Tab stop position", measure, PLACE, None);
        let mut choice = |name, options: Vec<&'static str>, value: &'static str| {
            cx.new(|cx| {
                let options = options.into_iter().map(SharedString::from).collect();
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.set(value.into(), w, cx);
                c
            })
        };
        let first = choice("First line", FIRST.to_vec(), was.first.map_or("", first_name));
        let line = choice("Line spacing", LINES.to_vec(), line);
        let tab_align = choice("Alignment", TAB_ALIGNS.map(|a| a.0).to_vec(), "Left");
        let tab_leader = choice("Leader", LEADERS.map(|a| a.0).to_vec(), "None");

        let mut watch = Vec::new();
        for a in [&left, &right, &by, &before, &after, &at] {
            watch.push(cx.observe(a, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for c in [&first, &line] {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.push(cx.observe(&first, |f, _, cx| f.first_chosen(cx)));
        watch.push(cx.observe(&line, |f, _, cx| f.line_chosen(cx)));
        // Enter among the boxes for a new tab stop adds it.
        watch.push(cx.subscribe(&tab_at, |f, _, _: &Confirmed, cx| f.add_tab(cx)));
        for c in [&tab_align, &tab_leader] {
            watch.push(cx.subscribe(c, |f, _, _: &Confirmed, cx| f.add_tab(cx)));
        }
        ParaForm {
            part: Part::Spacing,
            align: was.align,
            flags: was.flags,
            tabs: was.tabs.clone().unwrap_or_default(),
            was,
            left,
            right,
            first,
            by,
            before,
            after,
            line,
            at,
            tab_at,
            tab_align,
            tab_leader,
            said: None,
            _watch: watch,
        }
    }

    pub fn turn_to(&mut self, part: Part, cx: &mut Context<Self>) {
        self.part = part;
        cx.notify();
    }

    /// Another kind of first line comes with a distance to start from.
    fn first_chosen(&mut self, cx: &mut Context<Self>) {
        if &*self.first.read(cx).value(cx) != "None" && self.by.read(cx).value(cx).is_none() {
            let usual = if self.by.read(cx).measure() == Measure::Inches { 36.0 } else { 1.25 * 72.0 / 2.54 };
            self.by.update(cx, |a, cx| a.offer(a.measure(), usual, cx));
        }
        cx.notify();
    }

    /// Another kind of line height comes with a number to start from.
    fn line_chosen(&mut self, cx: &mut Context<Self>) {
        let (unit, usual) = match &*self.line.read(cx).value(cx) {
            "Multiple" => (Measure::Lines, 1.15),
            "At least" | "Exactly" => (Measure::Points, 12.0),
            _ => return cx.notify(),
        };
        let at = self.at.read(cx);
        if at.measure() != unit || at.value(cx).is_none() {
            self.at.update(cx, |a, cx| {
                a.limit(range_of(unit));
                a.offer(unit, usual, cx);
            });
        }
        cx.notify();
    }

    fn line_height(&self, cx: &App) -> Option<LineHeight> {
        let at = || self.at.read(cx).value(cx);
        Some(match &*self.line.read(cx).value(cx) {
            "Single" => LineHeight::Multiple(1.0),
            "1.5 lines" => LineHeight::Multiple(1.5),
            "Double" => LineHeight::Multiple(2.0),
            "Multiple" => LineHeight::Multiple(at()?),
            "At least" => LineHeight::AtLeast(at()?),
            "Exactly" => LineHeight::Exact(at()?),
            _ => return None,
        })
    }

    /// What the user changed, or what is wrong with it.
    pub fn changes(&self, cx: &App) -> Result<Vec<ParaChange>, SharedString> {
        let mut out = Vec::new();
        if let Some(a) = self.align.filter(|_| self.align != self.was.align) {
            out.push(ParaChange::Align(a));
        }

        // The box for the left side and the one for the first line both say where lines begin.
        let (left, by) = (self.left.read(cx).changed(cx)?, self.by.read(cx).changed(cx)?);
        let kind = self.first.read(cx).value(cx);
        let was = self.was.first.map_or("", first_name);
        let first = match &*kind {
            "" => None,
            "None" => (was != "None").then_some(0.0),
            _ if kind == was && by.is_none() => None,
            _ => {
                let by = self.by.read(cx).value(cx).ok_or("Say by how much the first line goes in or out.")?;
                Some(if &*kind == "Hanging" { -by } else { by })
            }
        };
        if left.is_some() || first.is_some() {
            let begins = left.or_else(|| self.left.read(cx).value(cx));
            let hangs = first.or(self.was.first).unwrap_or(0.0).min(0.0);
            if let Some(to) = begins.map(|b| b - hangs)
                && self.was.left.is_none_or(|l| (l - to).abs() >= 0.03)
            {
                out.push(ParaChange::Left(to));
            }
            out.extend(first.map(ParaChange::First));
        }
        out.extend(self.right.read(cx).changed(cx)?.map(ParaChange::Right));
        out.extend(self.before.read(cx).changed(cx)?.map(ParaChange::Before));
        out.extend(self.after.read(cx).changed(cx)?.map(ParaChange::After));

        let named = self.was.line.map_or("", |l| line_name(l).0);
        let line = self.line.read(cx).value(cx);
        let numbered = ["Multiple", "At least", "Exactly"].contains(&&*line);
        if *line != *named || (numbered && self.at.read(cx).changed(cx)?.is_some()) {
            out.push(ParaChange::Line(self.line_height(cx).ok_or("Give a number for the line spacing.")?));
        }
        for ((flag, now), was) in FLAGS.iter().zip(self.flags).zip(self.was.flags) {
            out.extend(now.filter(|_| now != was).map(flag.3));
        }
        if self.was.tabs.as_ref().map_or(!self.tabs.is_empty(), |t| *t != self.tabs) {
            out.push(ParaChange::Tabs(self.tabs.clone()));
        }
        Ok(out)
    }

    fn add_tab(&mut self, cx: &mut Context<Self>) {
        self.said = None;
        match self.tab_at.read(cx).changed(cx) {
            Err(wrong) => self.said = Some(wrong),
            Ok(None) => self.said = Some("Say where the tab stop is.".into()),
            Ok(Some(at)) => {
                let (align, leader) = (self.tab_align.read(cx).value(cx), self.tab_leader.read(cx).value(cx));
                let tab = Tab {
                    at,
                    align: TAB_ALIGNS.iter().find(|a| *a.0 == *align).map_or(TabAlign::Left, |a| a.1),
                    leader: LEADERS.iter().find(|l| *l.0 == *leader).and_then(|l| l.1),
                };
                self.tabs.retain(|t| (t.at - at).abs() >= 0.5);
                self.tabs.push(tab);
                self.tabs.sort_by(|a, b| a.at.total_cmp(&b.at));
                self.tab_at.update(cx, |a, cx| a.set(a.measure(), None, cx));
            }
        }
        cx.notify();
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn spacing(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let aligns = ALIGNS.map(|(image, name, a)| {
            let on = self.align == Some(a);
            div()
                .id(name)
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .debug_selector(|| name.to_string())
                .tab_index(0)
                .w(px(44.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.0))
                .border_1()
                .border_color(gpui::transparent_black())
                .when(on, |d| d.bg(t.surface).border_color(t.chosen_edge))
                .when(!on, |d| d.hover(|s| s.bg(t.press)))
                .focus_visible(|s| s.border_color(t.accent))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.align = Some(a);
                    cx.notify();
                }))
                .child(icon(image, 18.0, if on { t.accent } else { t.text }))
        });
        let pair = || div().flex().gap(px(12.0));
        let kind = self.first.read(cx).value(cx);
        let by = (!["", "None"].contains(&&*kind)).then(|| self.by.clone());
        let line = self.line.read(cx).value(cx);
        let at = ["Multiple", "At least", "Exactly"].contains(&&*line).then(|| self.at.clone());
        // A box that has no use for now leaves its place empty, so that nothing moves.
        let maybe = |name, a: Option<Entity<Amount>>| match a {
            Some(a) => labelled(name, a),
            None => div().flex_1(),
        };
        let aligns = div()
            .id("aligns")
            .role(Role::RadioGroup)
            .aria_label("Alignment")
            .flex()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(px(9.0))
            .bg(t.back)
            .children(aligns);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().flex().child(labelled("Alignment", div().flex().child(aligns))))
            .child(
                pair()
                    .child(labelled("Left indent", self.left.clone()))
                    .child(labelled("Right indent", self.right.clone()))
                    .child(labelled("First line", self.first.clone()))
                    .child(maybe("By", by)),
            )
            .child(
                pair()
                    .child(labelled("Space before", self.before.clone()))
                    .child(labelled("Space after", self.after.clone()))
                    .child(labelled("Line spacing", self.line.clone()))
                    .child(maybe("At", at)),
            )
            .child(self.flag(0, cx))
            .child(self.picture(cx))
            .into_any_element()
    }

    fn flag(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (name, meaning, ..) = FLAGS[i];
        let box_ = check(name, self.flags[i]).tab_index(0).on_click(cx.listener(move |f, _, _, cx| {
            f.flags[i] = Some(f.flags[i] != Some(true));
            cx.notify();
        }));
        let told = (!meaning.is_empty()).then(|| div().pl(px(25.0)).text_color(theme().quiet).child(meaning));
        div().flex().flex_col().items_start().child(box_).children(told)
    }

    /// The paragraph between two others, with lines in place of text.
    fn picture(&self, cx: &App) -> impl IntoElement + use<> {
        let t = theme();
        let value = |a: &Entity<Amount>| a.read(cx).value(cx).unwrap_or(0.0);
        let by = value(&self.by);
        let (first, hang) = match &*self.first.read(cx).value(cx) {
            "First line" => (by, 0.0),
            "Hanging" => (0.0, by),
            _ => (0.0, 0.0),
        };
        let (left, right) = (value(&self.left), value(&self.right));
        let same = self.flags[0] == Some(true);
        let gap = |a| if same { 0.0 } else { value(a) };
        let (before, after) = (gap(&self.before), gap(&self.after));
        let pitch = match self.line_height(cx) {
            Some(LineHeight::Multiple(n)) => 13.5 * n,
            Some(LineHeight::Exact(n)) => n,
            Some(LineHeight::AtLeast(n)) => n.max(13.5),
            None => 13.5,
        };
        let align = self.align.unwrap_or_default();
        let draw = move |b: Bounds<gpui::Pixels>, w: &mut Window| {
            // As wide as the text of a page of A4 with margins of an inch.
            let scale = (f32::from(b.size.width) - 32.0) / 451.0;
            let mut y = f32::from(b.top()) + 10.0;
            let mut line = |from: f32, to: f32, part: f32, high: f32, dark: bool| {
                let long = (to - from).max(0.0) * part;
                let x = match align {
                    _ if !dark => from,
                    Align::Center => from + (to - from - long) / 2.0,
                    Align::Right => to - long,
                    _ => from,
                };
                let at = point(b.left() + px(16.0 + x * scale), px(y + (high * scale - 4.0) / 2.0));
                let bar = Bounds::new(at, size(px(long * scale), px(4.0)));
                w.paint_quad(fill(bar, if dark { t.accent.opacity(0.75) } else { t.edge }).corner_radii(px(2.0)));
                y += high * scale;
            };
            let full = matches!(align, Align::Justify | Align::Distribute);
            let parts = if full { [1.0, 1.0, 1.0, 0.5] } else { [0.96, 0.9, 0.98, 0.5] };
            for part in [0.95, 0.6] {
                line(0.0, 451.0, part, 13.5, false);
            }
            line(0.0, 0.0, 0.0, before, false);
            for (i, part) in parts.into_iter().enumerate() {
                line(left + if i == 0 { first } else { hang }, 451.0 - right, part, pitch, true);
            }
            line(0.0, 0.0, 0.0, after, false);
            for part in [0.97, 0.92, 0.96, 0.9, 0.95, 0.9] {
                line(0.0, 451.0, part, 13.5, false);
            }
        };
        div()
            .id("picture")
            .role(Role::Image)
            .aria_label("Preview of the paragraph between two others")
            .h(px(148.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(t.line)
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, (), w, _| {
                        w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| draw(b, w));
                    },
                )
                .size_full(),
            )
    }

    fn breaks(&self, cx: &mut Context<Self>) -> AnyElement {
        let flags: Vec<_> = (1..FLAGS.len()).map(|i| self.flag(i, cx).into_any_element()).collect();
        div().flex().flex_col().gap(px(14.0)).children(flags).into_any_element()
    }

    fn stops(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let measure = self.tab_at.read(cx).measure();
        let row = |(i, tab): (usize, &Tab)| {
            let at = measure.write(tab.at);
            let align = TAB_ALIGNS.iter().find(|a| a.1 == tab.align).map_or("", |a| a.0);
            let leader = tab.leader.map_or(String::new(), |c| c.to_string().repeat(80));
            let name = format!("Remove the tab stop at {at}");
            div()
                .h(px(34.0))
                .flex_none()
                .pl(px(12.0))
                .pr(px(4.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(9.0))
                .bg(t.tile)
                .child(div().w(px(80.0)).flex_none().child(at))
                .child(div().w(px(70.0)).flex_none().text_color(t.quiet).child(align))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_color(t.faint).child(leader))
                .child(
                    div()
                        .id(("remove", i))
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .debug_selector(|| name)
                        .tab_index(0)
                        .size(px(26.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.0))
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .focus_visible(|s| s.border_color(t.accent))
                        .hover(|s| s.bg(t.press))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                        .on_click(cx.listener(move |f, _, _, cx| {
                            f.tabs.remove(i);
                            cx.notify();
                        }))
                        .child(icon("x", 11.0, t.quiet)),
                )
        };
        let rows: Vec<_> = self.tabs.iter().enumerate().map(row).collect();
        let none = match (&self.was.tabs, rows.is_empty()) {
            (None, true) => {
                Some("The selected paragraphs have different tab stops. One that is added here replaces them.")
            }
            (_, true) => Some("No tab stops of its own. The Tab key goes to the next usual stop."),
            _ => None,
        };
        let add = button("Add", false).h(px(30.0)).rounded(px(8.0)).on_click(cx.listener(|f, _, _, cx| f.add_tab(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(12.0))
                    .child(labelled("Position", self.tab_at.clone()))
                    .child(labelled("Alignment", self.tab_align.clone()))
                    .child(labelled("Leader", self.tab_leader.clone()))
                    .child(add),
            )
            .children(self.said.clone().map(|s| div().text_color(t.danger).child(s)))
            .children(none.map(|n| div().text_color(t.quiet).child(n)))
            .child(div().flex().flex_col().gap(px(4.0)).children(rows))
            .into_any_element()
    }
}

/// The least and the most for the number next to the line spacing.
fn range_of(unit: Measure) -> (f32, f32) {
    if unit == Measure::Lines { (0.06, 132.0) } else { (0.7, 1584.0) }
}

impl Render for ParaForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.part {
            Part::Spacing => self.spacing(cx),
            Part::Breaks => self.breaks(cx),
            Part::Tabs => self.stops(cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_heights_by_name() {
        assert_eq!(line_name(LineHeight::Multiple(1.0)), ("Single", None));
        assert_eq!(line_name(LineHeight::Multiple(1.5)), ("1.5 lines", None));
        assert_eq!(line_name(LineHeight::Multiple(1.08)), ("Multiple", Some((Measure::Lines, 1.08))));
        assert_eq!(line_name(LineHeight::Exact(14.0)), ("Exactly", Some((Measure::Points, 14.0))));
        assert_eq!([0.0, 12.0, -12.0].map(first_name), ["None", "First line", "Hanging"]);
    }
}
