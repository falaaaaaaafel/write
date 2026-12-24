//! What a line looks like: the boxes for its kind, its width and its colour, for every dialog that draws
//! some.
use crate::{
    amount::Confirmed,
    borders::{STYLES, WIDTHS},
    combo::{Combo, Leaving},
    desk::Desk,
    home::drawn_line,
    inks::{Inks, Row},
    kit::{card, line, radio_tile},
    size::px,
    theme::theme,
};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role, SharedString, Subscription,
    Window, div, prelude::*,
};
use write_doc::{Line, format::LineStyle};

pub struct LineBoxes {
    style: LineStyle,
    width: Entity<Combo>,
    ink: Entity<Inks>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for LineBoxes {}

impl Focusable for LineBoxes {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.width.focus_handle(cx)
    }
}

impl LineBoxes {
    pub fn new(pen: Line, desk: &Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let width = cx.new(|cx| {
            let names = WIDTHS.map(|w| SharedString::from(w.1)).to_vec();
            let mut c = Combo::new("Width", names, false, Leaving::Keeps, w, cx);
            c.set(WIDTHS.iter().find(|w| w.0 == pen.width).map_or("", |w| w.1).into(), w, cx);
            c
        });
        let ink = cx.new(|cx| {
            let mut i = Inks::new(Row::LETTERS, Some(None), desk, w, cx);
            i.choose(pen.color, cx);
            i
        });
        let watch = vec![
            cx.observe(&width, |_, _, cx| cx.notify()),
            cx.observe(&ink, |_, _, cx| cx.notify()),
            cx.subscribe(&width, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&ink, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        LineBoxes { style: pen.style, width, ink, _watch: watch }
    }

    /// The line, or what is wrong with its colour.
    pub fn line(&self, cx: &App) -> Result<Line, SharedString> {
        let name = self.width.read(cx).value(cx);
        let width = WIDTHS.iter().find(|w| *w.1 == *name).map_or(0.5, |w| w.0);
        Ok(Line { style: self.style, width, color: self.ink.read(cx).changed(cx)?.flatten() })
    }

    /// Leads to the colour that is written wrong.
    pub fn show_wrong(&self, w: &mut Window, cx: &mut App) {
        self.ink.focus_handle(cx).focus(w, cx);
    }
}

impl Render for LineBoxes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let styles = STYLES.into_iter().filter_map(|(style, name)| Some((style?, name)));
        let styles = styles.map(|(style, name)| {
            let on = self.style == style;
            let picture = drawn_line(style, 1.25, t.text).w(px(56.0)).h(px(10.0));
            radio_tile(name, on, picture).gap(px(4.0)).h(px(46.0)).on_click(cx.listener(move |f, _, _, cx| {
                f.style = style;
                cx.notify();
            }))
        });
        let styles = div()
            .id("line-styles")
            .role(Role::RadioGroup)
            .aria_label("Style")
            .p(px(7.0))
            .flex()
            .gap(px(4.0))
            .children(styles);
        card(
            Some("Line"),
            vec![
                styles.into_any_element(),
                line("Width", div().w(px(104.0)).flex_none().child(self.width.clone())).into_any_element(),
                line("Color", self.ink.clone()).into_any_element(),
            ],
        )
    }
}
