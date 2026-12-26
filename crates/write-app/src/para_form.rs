//! Boxes for all that can be said about a paragraph. Dialogs for paragraphs and for styles show it.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    kit::{button, card, icon, labelled, line, pair, radio, segments, switch_line},
    shift::Shift,
    size::{px, usual},
    theme::theme,
};
use gpui::{
    AnyElement, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    Role, SharedString, Subscription, Window, canvas, div, fill, point, prelude::*, size,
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
    ("text-align-left", "Left aligned", Align::Left),
    ("text-align-center", "Centered", Align::Center),
    ("text-align-right", "Right aligned", Align::Right),
    ("text-align-justify", "Justified", Align::Justify),
];

const WAYS: [(&str, &str, bool); 2] =
    [("paragraph-ltr", "Left-to-right", false), ("paragraph-rtl", "Right-to-left", true)];

/// What the indents are called where lines begin on the right.
const BACK: (&str, &str) = ("Before text", "After text");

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
    /// Whether text runs from right to left.
    back: Option<bool>,
    align: Option<Align>,
    left: Entity<Amount>,
    right: Entity<Amount>,
    first: Shift,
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
    back: Option<bool>,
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

impl ParaForm {
    pub fn new(look: &Look, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let was = Was {
            back: look.para(|p| p.bidi),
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
        let by = amount("By", measure, SPACE, None);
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
        let line = choice("Line spacing", LINES.to_vec(), line);
        let tab_align = choice("Alignment", TAB_ALIGNS.map(|a| a.0).to_vec(), "Left");
        let tab_leader = choice("Leader", LEADERS.map(|a| a.0).to_vec(), "None");
        let usual = if measure == Measure::Inches { 36.0 } else { 1.25 * 72.0 / 2.54 };
        let ask = "Say by how much the first line goes in or out.";
        let first = Shift::new("First line", FIRST, (was.first, usual), ask, by, w, cx);

        let mut watch: Vec<_> = first.watch(|f: &Self| &f.first, cx).into();
        for a in [&left, &right, &before, &after, &at] {
            watch.push(cx.observe(a, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.push(cx.subscribe(&line, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        watch.push(cx.observe(&line, |f, _, cx| f.line_chosen(cx)));
        // Enter among the boxes for a new tab stop adds it.
        watch.push(cx.subscribe(&tab_at, |f, _, _: &Confirmed, cx| f.add_tab(cx)));
        for c in [&tab_align, &tab_leader] {
            watch.push(cx.subscribe(c, |f, _, _: &Confirmed, cx| f.add_tab(cx)));
        }
        let form = ParaForm {
            part: Part::Spacing,
            back: was.back,
            align: was.align,
            flags: was.flags,
            tabs: was.tabs.clone().unwrap_or_default(),
            was,
            left,
            right,
            first,
            before,
            after,
            line,
            at,
            tab_at,
            tab_align,
            tab_leader,
            said: None,
            _watch: watch,
        };
        form.name_sides(cx);
        form
    }

    pub fn turn_to(&mut self, part: Part, cx: &mut Context<Self>) {
        self.part = part;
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
        let turned = self.back != self.was.back;
        out.extend(self.back.filter(|_| turned).map(ParaChange::FromRight));
        let was = if turned { self.was.align.map(across) } else { self.was.align };
        if let Some(a) = self.align.filter(|_| self.align != was) {
            out.push(ParaChange::Align(a));
        }

        // The box for the left side and the one for the first line both say where lines begin.
        let (left, first) = (self.left.read(cx).changed(cx)?, self.first.changed(cx)?);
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
        let kind = self.line.read(cx).value(cx);
        let numbered = ["Multiple", "At least", "Exactly"].contains(&&*kind);
        if *kind != *named || (numbered && self.at.read(cx).changed(cx)?.is_some()) {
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

    fn name_sides(&self, cx: &mut Context<Self>) {
        let (begin, end) = if self.back == Some(true) { BACK } else { ("Left", "Right") };
        self.left.update(cx, |a, cx| a.call(begin, cx));
        self.right.update(cx, |a, cx| a.call(end, cx));
    }

    /// Lines that begin on the other side end on the other side, too.
    fn turn(&mut self, back: bool, cx: &mut Context<Self>) {
        if self.back != Some(back) {
            self.back = Some(back);
            self.align = self.align.map(across);
            self.name_sides(cx);
            cx.notify();
        }
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn spacing(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let aligns = ALIGNS.map(|(image, name, a)| {
            let on = self.align == Some(a);
            radio(name, on)
                .w(px(44.0))
                .h(px(26.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.align = Some(a);
                    cx.notify();
                }))
                .child(icon(image, 18.0, if on { t.accent } else { t.text }))
        });
        let at = ALIGNS.iter().position(|a| self.align == Some(a.2));
        let aligns = segments("aligns", at, aligns.into(), w, cx).role(Role::RadioGroup).aria_label("Alignment");
        let ways = WAYS.map(|(image, name, back)| {
            let on = self.back == Some(back);
            radio(name, on)
                .w(px(44.0))
                .h(px(26.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(back, cx)))
                .child(icon(image, 18.0, if on { t.accent } else { t.text }))
        });
        let at = WAYS.iter().position(|a| self.back == Some(a.2));
        let ways = segments("ways", at, ways.into(), w, cx).role(Role::RadioGroup).aria_label("Direction");
        let (begin, end) = if self.back == Some(true) { BACK } else { ("Left indent", "Right indent") };
        let by = self.first.is_on(cx).then(|| self.first.by.clone());
        let kind = self.line.read(cx).value(cx);
        let at_ = ["Multiple", "At least", "Exactly"].contains(&&*kind).then(|| self.at.clone());
        let amount = |name, a: &Entity<Amount>| line(name, div().w(px(104.0)).flex_none().child(a.clone()));
        let choice = |name, c: &Entity<Combo>| line(name, div().w(px(126.0)).flex_none().child(c.clone()));
        // A box that has no use for now leaves its place empty, so that nothing moves.
        let maybe = |name, a: Option<Entity<Amount>>| a.map_or(div().min_h(px(44.0)), |a| amount(name, &a));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(None, vec![pair(line("Direction", ways), line("Alignment", aligns)).into_any_element()]))
            .child(card(
                Some("Indentation"),
                vec![
                    pair(amount(begin, &self.left), amount(end, &self.right)).into_any_element(),
                    pair(choice("First line", &self.first.kind), maybe("By", by)).into_any_element(),
                ],
            ))
            .child(card(
                Some("Spacing"),
                vec![
                    pair(amount("Space before", &self.before), amount("Space after", &self.after)).into_any_element(),
                    pair(choice("Line spacing", &self.line), maybe("At", at_)).into_any_element(),
                    self.flag(0, cx),
                ],
            ))
            .child(self.picture(cx))
            .into_any_element()
    }

    fn flag(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let (name, meaning, ..) = FLAGS[i];
        switch_line(name, meaning, self.flags[i])
            .on_click(cx.listener(move |f, _, _, cx| {
                f.flags[i] = Some(f.flags[i] != Some(true));
                cx.notify();
            }))
            .into_any_element()
    }

    /// The paragraph between two others, with lines in place of text.
    fn picture(&self, cx: &App) -> impl IntoElement + use<> {
        let t = theme();
        let value = |a: &Entity<Amount>| a.read(cx).value(cx).unwrap_or(0.0);
        let first = self.first.value(cx).unwrap_or(0.0);
        let (first, hang) = (first.max(0.0), (-first).max(0.0));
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
        let (align, back) = (self.align.unwrap_or_default(), self.back == Some(true));
        let draw = move |b: Bounds<gpui::Pixels>, w: &mut Window| {
            // As wide as the text of a page of A4 with margins of an inch.
            let scale = (usual(b.size.width) - 32.0) / 451.0;
            let mut y = usual(b.top()) + 10.0;
            let mut line = |from: f32, to: f32, part: f32, high: f32, dark: bool| {
                let (from, to) = if back { (451.0 - to, 451.0 - from) } else { (from, to) };
                let long = (to - from).max(0.0) * part;
                let x = match align {
                    Align::Center if dark => from + (to - from - long) / 2.0,
                    Align::Right if dark => to - long,
                    Align::Left if dark => from,
                    _ if back => to - long,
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
        let name = "Preview of the paragraph between two others";
        div()
            .id("picture")
            .role(Role::Image)
            .aria_label(name)
            .debug_selector(|| name.to_string())
            .h(px(142.0))
            .rounded(px(16.0))
            .bg(t.surface)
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
        card(None, (1..FLAGS.len()).map(|i| self.flag(i, cx)).collect()).into_any_element()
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
                .h(px(40.0))
                .pl(px(14.0))
                .pr(px(7.0))
                .flex()
                .items_center()
                .gap(px(12.0))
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
                        .rounded_full()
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
                .into_any_element()
        };
        let rows: Vec<_> = self.tabs.iter().enumerate().map(row).collect();
        let none = match (&self.was.tabs, rows.is_empty()) {
            (None, true) => {
                Some("The selected paragraphs have different tab stops. One that is added here replaces them.")
            }
            (_, true) => Some("No tab stops of its own. The Tab key goes to the next usual stop."),
            _ => None,
        };
        let add = button("Add", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| f.add_tab(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .bg(t.surface)
                    .flex()
                    .items_end()
                    .gap(px(12.0))
                    .child(labelled("Position", self.tab_at.clone()))
                    .child(labelled("Alignment", self.tab_align.clone()))
                    .child(labelled("Leader", self.tab_leader.clone()))
                    .child(add),
            )
            .children(self.said.clone().map(|s| div().px(px(14.0)).text_color(t.danger).child(s)))
            .children(none.map(|n| div().px(px(14.0)).text_color(t.quiet).child(n)))
            .when(!rows.is_empty(), |d| d.child(card(None, rows)))
            .into_any_element()
    }
}

/// The same side seen from the other one.
fn across(a: Align) -> Align {
    match a {
        Align::Left => Align::Right,
        Align::Right => Align::Left,
        a => a,
    }
}

/// The least and the most for the number next to the line spacing.
fn range_of(unit: Measure) -> (f32, f32) {
    if unit == Measure::Lines { (0.06, 132.0) } else { (0.7, 1584.0) }
}

impl Render for ParaForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.part {
            Part::Spacing => self.spacing(w, cx),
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
    }
}
