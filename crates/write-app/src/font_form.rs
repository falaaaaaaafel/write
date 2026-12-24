//! All that can be said about letters, for the dialog with that name.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    home::{font_choices, kind_of, read_size, size_name},
    inks::{Inks, Row},
    kit::{card, line, mark_box, pair, switch, switch_line},
    preview::preview,
    shift::Shift,
    size::px,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use std::sync::Arc;
use write_doc::{CharChange, SIZE_RANGE, SIZES, format::LineStyle};
use write_session::{Look, Toggle};

const EMPHASIS: [(&str, &str, Toggle); 2] =
    [("text-b", "Bold", Toggle::Bold), ("text-italic", "Italic", Toggle::Italic)];

/// Two that stand next to each other do not go together.
const EFFECTS: [[(&str, Toggle); 2]; 3] = [
    [("Strikethrough", Toggle::Strike), ("Double strikethrough", Toggle::DoubleStrike)],
    [("Superscript", Toggle::Super), ("Subscript", Toggle::Sub)],
    [("Small caps", Toggle::SmallCaps), ("All caps", Toggle::AllCaps)],
];
const HIDDEN: (&str, Toggle) = ("Hidden", Toggle::Hidden);

const NO_LINE: &str = "None";
const LINES: [(&str, &str); 8] = [
    ("Single", "single"),
    ("Words only", "words"),
    ("Double", "double"),
    ("Thick", "thick"),
    ("Dotted", "dotted"),
    ("Dashed", "dash"),
    ("Dot-dash", "dotDash"),
    ("Wave", "wave"),
];

const TABS: [&str; 2] = ["Font", "Advanced"];

pub struct FontForm {
    desk: Entity<Desk>,
    tab: usize,
    /// How the letters look now.
    was: Arc<Look>,
    /// What was switched on or off.
    turned: Vec<(Toggle, bool)>,
    font: Entity<Combo>,
    size: Entity<Combo>,
    ink: Entity<Inks>,
    line: Entity<Combo>,
    line_ink: Entity<Inks>,
    scale: Entity<Amount>,
    spacing: Shift,
    position: Shift,
    kerned: Option<bool>,
    kern_from: Entity<Amount>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for FontForm {}

impl Focusable for FontForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.font.focus_handle(cx)
    }
}

/// The name of a line below letters. One that is not offered here has none.
fn line_name(now: Option<(LineStyle, bool)>, words: bool) -> &'static str {
    let Some(now) = now else { return NO_LINE };
    let same = |value| (value == "words") == words && kind_of(value) == now;
    LINES.iter().find(|l| same(l.1)).map_or("", |l| l.0)
}

impl FontForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let was = desk.read(cx).session().borrow().look();
        let mut choice = |name, options: Vec<SharedString>, free, value: SharedString| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options, free, Leaving::Keeps, w, cx);
                c.set(value, w, cx);
                c
            })
        };
        let name = was.letter(|f| f.ascii.clone()).map_or(String::new(), |f| f.to_string());
        let font = choice("Font", vec![], true, name.into());
        let sizes = SIZES.iter().map(|s| size_name(*s).into()).collect();
        let size = choice("Font Size", sizes, true, was.letter(|f| f.size).map_or("".into(), |s| size_name(s).into()));
        let names = std::iter::once(NO_LINE).chain(LINES.map(|l| l.0)).map(Into::into).collect();
        let now = was.letter(|f| (f.underline, f.underline_words)).map_or("", |(line, words)| line_name(line, words));
        let below = choice("Underline", names, false, now.into());
        let (fonts, face) = font_choices(&desk, cx);
        font.update(cx, |c, _| c.offer(fonts, Some(face)));
        let ink = cx.new(|cx| Inks::new(Row::LETTERS, was.letter(|f| f.color), &desk, w, cx));
        let line_ink = cx.new(|cx| Inks::new(Row::UNDERLINE, was.letter(|f| f.underline_color), &desk, w, cx));

        let mut amount = |name, m, range, value: Option<f32>| cx.new(|cx| Amount::new(name, m, range, value, w, cx));
        let scale = amount("Scale", Measure::Percent, (0.01, 6.0), was.letter(|f| f.scale));
        let [by, up] = ["Spacing by", "Position by"].map(|n| amount(n, Measure::Points, (0.0, 1584.0), None));
        let from = was.letter(|f| f.kern_from);
        let kern_from = amount("Kerning from", Measure::Points, SIZE_RANGE, from.flatten());
        for (a, step) in [(&by, 0.1), (&up, 1.0), (&kern_from, 1.0)] {
            a.update(cx, |a, _| a.step_by(step));
        }
        let ask = "Say by how many points.";
        let names = ["Normal", "Expanded", "Condensed"];
        let spacing = Shift::new("Spacing", names, (was.letter(|f| f.spacing), 1.0), ask, by, w, cx);
        let names = ["Normal", "Raised", "Lowered"];
        let position = Shift::new("Position", names, (was.letter(|f| f.raise), 3.0), ask, up, w, cx);

        let mut watch = Vec::new();
        for c in [&font, &size, &below] {
            watch.push(cx.observe(c, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for i in [&ink, &line_ink] {
            watch.push(cx.observe(i, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(i, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for a in [&scale, &kern_from] {
            watch.push(cx.observe(a, |_, _, cx| cx.notify()));
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.extend(spacing.watch(|f: &Self| &f.spacing, cx));
        watch.extend(position.watch(|f: &Self| &f.position, cx));
        FontForm {
            desk,
            tab: 0,
            turned: vec![],
            font,
            size,
            ink,
            line: below,
            line_ink,
            scale,
            spacing,
            position,
            kerned: from.map(|f| f.is_some()),
            kern_from,
            was,
            _watch: watch,
        }
    }

    /// Whether all of the letters have this, or none of them.
    fn has(&self, t: Toggle) -> Option<bool> {
        let turned = self.turned.iter().find(|x| x.0 == t).map(|x| x.1);
        turned.or_else(|| self.was.letter(|f| t.of(f)))
    }

    /// Switches something on, or off when it is on. What does not go together with it goes off.
    fn turn(&mut self, t: Toggle, cx: &mut Context<Self>) {
        let on = self.has(t) != Some(true);
        let mut set = |t, on| {
            self.turned.retain(|x| x.0 != t);
            self.turned.push((t, on));
        };
        set(t, on);
        if on && let Some(pair) = EFFECTS.iter().find(|p| p.iter().any(|e| e.1 == t)) {
            pair.iter().filter(|e| e.1 != t).for_each(|e| set(e.1, false));
        }
        cx.notify();
    }

    /// The kind of line below the letters that was chosen, if another one was.
    fn new_line(&self, cx: &App) -> Option<Option<&'static str>> {
        let now = self.line.read(cx).value(cx);
        let was = self.was.letter(|f| (f.underline, f.underline_words));
        if now.is_empty() || was.is_some_and(|(line, words)| line_name(line, words) == &*now) {
            return None;
        }
        Some(LINES.iter().find(|l| *l.0 == *now).map(|l| l.1))
    }

    /// What the user changed, or what is wrong with it.
    fn changes(&self, cx: &App) -> Result<Vec<CharChange>, SharedString> {
        let mut out = Vec::new();
        let font = self.font.read(cx).value(cx);
        if !font.is_empty() && self.was.letter(|f| f.ascii.clone()).is_none_or(|f| *f != *font) {
            out.push(CharChange::Font(font.to_string().into()));
        }
        let text = self.size.read(cx).value(cx);
        if !text.is_empty() {
            let wrong = || format!("“Font Size” must be from {} to {}.", SIZE_RANGE.0, SIZE_RANGE.1);
            let size = read_size(&text).ok_or_else(wrong)?;
            out.extend((self.was.letter(|f| f.size) != Some(size)).then_some(CharChange::Size(size)));
        }
        out.extend(self.ink.read(cx).changed(cx)?.map(CharChange::Color));
        let line = self.new_line(cx);
        out.extend(line.map(CharChange::Underline));
        if line != Some(None) {
            out.extend(self.line_ink.read(cx).changed(cx)?.map(CharChange::UnderlineColor));
        }
        // What goes off goes first, as it may be the other side of what comes on.
        let turned = |to: bool| self.turned.iter().filter(move |x| x.1 == to);
        let differs = |x: &&(Toggle, bool)| self.was.letter(|f| x.0.of(f)) != Some(x.1);
        out.extend(turned(false).chain(turned(true)).filter(differs).map(|x| x.0.change(x.1)));

        out.extend(self.scale.read(cx).changed(cx)?.map(CharChange::Stretch));
        out.extend(self.spacing.changed(cx)?.map(CharChange::Spacing));
        out.extend(self.position.changed(cx)?.map(CharChange::Raise));
        let was = self.was.letter(|f| f.kern_from);
        match self.kerned {
            Some(true) if was.flatten().is_none() || self.kern_from.read(cx).changed(cx)?.is_some() => {
                out.push(CharChange::Kern(Some(self.kern_from.read(cx).given(cx)?)));
            }
            Some(false) if was != Some(None) => out.push(CharChange::Kern(None)),
            _ => {}
        }
        Ok(out)
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn letters(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let end = || div().flex().items_center().justify_end();
        let emphasis = EMPHASIS.map(|(image, name, what)| {
            mark_box(image, name, self.has(what) == Some(true))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(what, cx)))
        });
        let mut lines = vec![
            line(
                "Font",
                end()
                    .gap(px(8.0))
                    .child(div().w(px(218.0)).child(self.font.clone()))
                    .child(div().w(px(74.0)).child(self.size.clone())),
            ),
            line("Emphasis", end().gap(px(2.0)).children(emphasis)),
            line("Color", self.ink.clone()),
            line("Underline", div().w(px(150.0)).child(self.line.clone())),
        ];
        if ![NO_LINE, ""].contains(&&*self.line.read(cx).value(cx)) {
            lines.push(line("Underline color", self.line_ink.clone()));
        }
        let effect = |(name, what): (&'static str, Toggle), meaning| {
            switch_line(name, meaning, self.has(what)).on_click(cx.listener(move |f, _, _, cx| f.turn(what, cx)))
        };
        let mut effects: Vec<_> =
            EFFECTS.map(|[a, b]| pair(effect(a, ""), effect(b, "")).into_any_element()).into_iter().collect();
        effects.push(effect(HIDDEN, "Neither shown on the page nor printed.").into_any_element());
        vec![
            card(None, lines.into_iter().map(|l| l.into_any_element()).collect()).into_any_element(),
            card(Some("Effects"), effects).into_any_element(),
        ]
    }

    fn advanced(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let amount = |name, a: &Entity<Amount>| line(name, div().w(px(104.0)).flex_none().child(a.clone()));
        // A box that has no use for now leaves its place empty, so that nothing moves.
        let shift = |name, s: &Shift, cx: &App| {
            let by = if s.is_on(cx) { amount("By", &s.by) } else { div().min_h(px(44.0)) };
            pair(line(name, div().w(px(126.0)).flex_none().child(s.kind.clone())), by).into_any_element()
        };
        let kerning = switch("Kerning", self.kerned)
            .flex_1()
            .flex_row_reverse()
            .justify_between()
            .on_click(cx.listener(|f, _, _, cx| f.kern(cx)));
        let from = if self.kerned == Some(true) { amount("From", &self.kern_from) } else { div().min_h(px(44.0)) };
        let lines = vec![
            pair(amount("Scale", &self.scale), div().min_h(px(44.0))).into_any_element(),
            shift("Spacing", &self.spacing, cx),
            shift("Position", &self.position, cx),
            pair(div().min_h(px(44.0)).px(px(13.0)).flex().items_center().child(kerning), from).into_any_element(),
        ];
        let note = "Kerning moves pairs of letters such as AV closer together, in letters of this size and larger.";
        vec![
            card(Some("Character spacing"), lines).into_any_element(),
            div().px(px(14.0)).text_color(crate::theme::theme().quiet).child(note).into_any_element(),
        ]
    }

    /// Kerning on, from the size of the letters on, or off.
    fn kern(&mut self, cx: &mut Context<Self>) {
        self.kerned = Some(self.kerned != Some(true));
        if self.kerned == Some(true) && self.kern_from.read(cx).value(cx).is_none() {
            let size = self.was.letter(|f| f.size).unwrap_or(1.0);
            self.kern_from.update(cx, |a, cx| a.offer(Measure::Points, size, cx));
        }
        cx.notify();
    }
}

impl Render for FontForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes(cx).unwrap_or_default();
        let sheet = preview("Preview of the letters", (&changes, &[]), 900.0, &self.desk, cx);
        let parts = if self.tab == 0 { self.letters(cx) } else { self.advanced(cx) };
        let hidden = self.has(Toggle::Hidden) == Some(true);
        div().flex().flex_col().gap(px(12.0)).child(sheet.when(hidden, |d| d.opacity(0.4))).children(parts)
    }
}

impl Form for Entity<FontForm> {
    fn tabs(&self) -> &'static [&'static str] {
        &TABS
    }
    fn turn_to(&self, tab: usize, cx: &mut App) {
        self.update(cx, |f, cx| {
            f.tab = tab;
            cx.notify();
        });
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (580.0, Some(566.0))
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let changes = self.read(cx).changes(cx)?;
        Ok((!changes.is_empty()).then(|| Deed::change(move |s| s.format_all(&changes))))
    }
}
