//! A box for a number with its unit, such as “1.27 cm”.
use crate::{
    field::{Field, Typed},
    keytips::{Does, listing},
    kit::{boxed, icon},
    size::px,
    theme::theme,
};
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::Paper;

/// Enter was pressed in a box: what it is part of is filled in.
pub struct Confirmed;

/// Another number was chosen with the arrows, or left behind in the box. A box in the ribbon has no OK
/// to wait for.
pub struct Moved;

/// What the numbers in a box count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
    Centimeters,
    Inches,
    Points,
    /// Hundredths of what is usual, which counts as one.
    Percent,
    /// Times the height of a line.
    Lines,
    Count,
}

impl Measure {
    /// What lengths are measured in where this paper is used.
    pub fn with(paper: Paper) -> Measure {
        match paper {
            Paper::Letter => Measure::Inches,
            Paper::A4 => Measure::Centimeters,
        }
    }

    /// How many points one of it is. What is not a length counts as itself.
    fn points(self) -> f32 {
        match self {
            Measure::Centimeters => 72.0 / 2.54,
            Measure::Inches => 72.0,
            Measure::Percent => 0.01,
            _ => 1.0,
        }
    }

    /// How far one press of an arrow goes.
    fn step(self) -> f32 {
        match self {
            Measure::Centimeters | Measure::Inches => 0.1,
            Measure::Points => 6.0,
            Measure::Percent => 10.0,
            Measure::Lines => 0.5,
            Measure::Count => 1.0,
        }
    }

    pub fn write(self, value: f32) -> String {
        let n = format!("{:.2}", value / self.points());
        let n = n.trim_end_matches('0').trim_end_matches('.');
        let n = if n == "-0" { "0" } else { n };
        match self {
            Measure::Centimeters => format!("{n} cm"),
            Measure::Inches => format!("{n}\""),
            Measure::Points => format!("{n} pt"),
            Measure::Percent => format!("{n}%"),
            Measure::Lines | Measure::Count => n.into(),
        }
    }

    /// The value of a text, which may name another unit of length.
    pub fn read(self, text: &str) -> Option<f32> {
        let text = text.trim().to_lowercase();
        let end = text.find(|c: char| c.is_alphabetic() || "\"″%".contains(c)).unwrap_or(text.len());
        let n: f32 = text[..end].trim().replace(',', ".").replace('−', "-").parse().ok()?;
        let length = !matches!(self, Measure::Percent | Measure::Lines | Measure::Count);
        let one = match text[end..].trim() {
            "" => self.points(),
            "%" if self == Measure::Percent => self.points(),
            _ if !length => return None,
            "cm" => 72.0 / 2.54,
            "mm" => 7.2 / 2.54,
            "\"" | "″" | "in" | "inch" | "inches" => 72.0,
            "pt" | "pts" | "point" | "points" => 1.0,
            "pi" | "pc" => 12.0,
            _ => return None,
        };
        let whole = self != Measure::Count || n.fract() == 0.0;
        (n.is_finite() && whole).then_some(n * one)
    }

    /// The next value on a scale of steps.
    fn next(self, step: f32, value: f32, up: bool) -> f32 {
        let at = value / self.points() / step;
        let to = if up { (at + 0.01).floor() + 1.0 } else { (at - 0.01).ceil() - 1.0 };
        to * step * self.points()
    }
}

pub struct Amount {
    field: Entity<Field>,
    measure: Measure,
    /// The least and the most that it may be.
    range: (f32, f32),
    /// How far an arrow goes, when that is another step than usual.
    step: Option<f32>,
    /// The text that was put into the box.
    was: String,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for Amount {}
impl EventEmitter<Moved> for Amount {}

impl Focusable for Amount {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Amount {
    /// A box for a value, which stays empty when there is not one.
    pub fn new(
        name: impl Into<SharedString>,
        measure: Measure,
        range: (f32, f32),
        value: Option<f32>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| Field::new(name, "", w, cx));
        let watch = cx.subscribe_in(&field, w, |a, _, e: &Typed, _, cx| match e {
            Typed::Step(down) => a.step(!down, cx),
            Typed::Enter(_) => cx.emit(Confirmed),
            Typed::Changed(_) => cx.notify(),
            Typed::Left => a.tidy(cx),
        });
        let mut out = Amount { field, measure, range, step: None, was: String::new(), _watch: watch };
        out.set(measure, value, cx);
        out
    }

    /// Puts in another value, which counts as the one that was there.
    pub fn set(&mut self, measure: Measure, value: Option<f32>, cx: &mut Context<Self>) {
        self.measure = measure;
        self.was = value.map_or(String::new(), |v| measure.write(v));
        self.show(&self.was.clone(), cx);
    }

    /// Shows what the selected text has, when that is another value than before.
    pub fn follow(&mut self, value: Option<f32>, cx: &mut Context<Self>) {
        if value.map_or(String::new(), |v| self.measure.write(v)) != self.was {
            self.set(self.measure, value, cx);
        }
    }

    /// Forgets what was typed.
    pub fn revert(&self, cx: &mut Context<Self>) {
        self.show(&self.was, cx);
    }

    /// Gives it another name, as when it is about something else now.
    pub fn call(&mut self, name: &'static str, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.call(name.into(), cx));
    }

    pub fn measure(&self) -> Measure {
        self.measure
    }

    pub fn limit(&mut self, range: (f32, f32)) {
        self.range = range;
    }

    /// Lets the arrows go in steps of so many of what the box counts.
    pub fn step_by(&mut self, step: f32) {
        self.step = Some(step);
    }

    /// Fills in a value that is as good as one that was typed.
    pub fn offer(&mut self, measure: Measure, value: f32, cx: &mut Context<Self>) {
        self.set(measure, None, cx);
        self.show(&measure.write(value), cx);
    }

    fn show(&self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set(text, cx));
        cx.notify();
    }

    fn text<'a>(&self, cx: &'a gpui::App) -> &'a str {
        self.field.read(cx).text()
    }

    /// The value, if there is one that can be used.
    pub fn value(&self, cx: &gpui::App) -> Option<f32> {
        self.measure.read(self.text(cx)).filter(|v| self.range.0 - 0.01 <= *v && *v <= self.range.1 + 0.01)
    }

    /// The value when the user gave another one, or else what is wrong with it.
    pub fn changed(&self, cx: &gpui::App) -> Result<Option<f32>, SharedString> {
        let text = self.text(cx).trim();
        if text == self.was || text.is_empty() {
            return Ok(None);
        }
        self.given(cx).map(Some)
    }

    /// The value where there has to be one, or else what is wrong.
    pub fn given(&self, cx: &gpui::App) -> Result<f32, SharedString> {
        let [least, most] = [self.range.0, self.range.1].map(|v| self.measure.write(v));
        let wrong = || format!("“{}” must be from {least} to {most}.", self.field.read(cx).name()).into();
        self.value(cx).ok_or_else(wrong)
    }

    fn step(&mut self, up: bool, cx: &mut Context<Self>) {
        let now = self.measure.read(self.text(cx)).unwrap_or(0.0);
        let step = self.step.unwrap_or(self.measure.step());
        // Where there is no room for the least, there is none for the most either.
        let to = self.measure.next(step, now, up).min(self.range.1).max(self.range.0);
        self.show(&self.measure.write(to), cx);
        cx.emit(Moved);
    }

    /// Writes what was typed in the usual way.
    fn tidy(&mut self, cx: &mut Context<Self>) {
        if let Some(v) = self.value(cx).filter(|_| self.text(cx) != self.was) {
            self.show(&self.measure.write(v), cx);
        }
        if self.text(cx) != self.was {
            cx.emit(Moved);
        }
    }
}

impl Render for Amount {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let arrow = |up: bool, cx: &mut Context<Self>| {
            let name: SharedString =
                format!("{} {}", self.field.read(cx).name(), if up { "up" } else { "down" }).into();
            div()
                .id(if up { "more" } else { "less" })
                .debug_selector(|| name.to_string())
                .relative()
                .w(px(20.0))
                .h(px(13.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .hover(|s| s.bg(t.hover))
                .active(|s| s.bg(t.press))
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |a, _, _, cx| a.step(up, cx)))
                .child(icon(if up { "caret-up" } else { "caret-down" }, 9.0, t.quiet))
                .child(listing(name, Does::Nothing))
        };
        boxed(self.focus_handle(cx).is_focused(w))
            .pr(px(6.0))
            .child(self.field.clone())
            .child(div().flex_none().flex().flex_col().child(arrow(true, cx)).child(arrow(false, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::Measure::*;

    #[test]
    fn numbers_with_units() {
        assert_eq!([Centimeters, Inches, Points, Lines].map(|m| m.write(36.0)), ["1.27 cm", "0.5\"", "36 pt", "36"]);
        assert_eq!(Lines.write(1.15), "1.15");
        assert_eq!(Points.write(-0.001), "0 pt");
        let near = |text: &str, points: f32| {
            let v = Centimeters.read(text).unwrap();
            assert!((v - points).abs() < 0.01, "{text}: {v}");
        };
        near("1,27", 36.0);
        near(" 1.27 CM", 36.0);
        near("12.7mm", 36.0);
        near("-.5in", -36.0);
        near("½".replace('½', "0.5\"").as_str(), 36.0);
        near("36pt", 36.0);
        near("3 pi", 36.0);
        assert_eq!(["", "cm", "a lot", "1 m", "1 2 cm", "inf"].map(|t| Centimeters.read(t)), [None; 6]);
        assert_eq!((Percent.write(1.5), Percent.write(0.333)), ("150%".into(), "33.3%".into()));
        assert_eq!(["150", "150 %", "1.5 cm"].map(|t| Percent.read(t)), [Some(1.5), Some(1.5), None]);
        assert_eq!(
            [Lines.read("1.5"), Lines.read("1.5 cm"), Count.read("4"), Count.read("4.5")],
            [Some(1.5), None, Some(4.0), None]
        );
    }

    #[test]
    fn steps_go_to_round_numbers() {
        assert_eq!(
            [(8.0, true), (8.0, false), (6.0, true), (6.0, false)].map(|(v, up)| Points.next(6.0, v, up)),
            [12.0, 6.0, 12.0, 0.0]
        );
        assert_eq!(Centimeters.write(Centimeters.next(0.1, 36.0, true)), "1.3 cm");
        assert_eq!(Lines.next(0.5, 1.15, true), 1.5);
    }
}
