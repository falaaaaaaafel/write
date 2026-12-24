//! A row or a chart of colours to choose from, with a box for the code of any other.
use crate::{
    amount::Confirmed,
    desk::Desk,
    field::{Field, Typed},
    home::{STANDARD, hex, swatch},
    kit::{framed, icon},
    size::px,
    theme::theme,
};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role, SharedString,
    Subscription, Toggled, Window, div, prelude::*,
};
use write_doc::{format::Rgb, theme::Paint};

/// What a row of colours is for. Where there are two of them, their names differ.
#[derive(Clone, Copy)]
pub struct Row {
    /// Stands before the names of the colours.
    pub of: &'static str,
    /// What there is without a colour.
    pub none: &'static str,
    /// The name of the box.
    pub code: &'static str,
    /// Shows the lighter and darker ones too, and those of every document.
    pub chart: bool,
}

impl Row {
    pub const LETTERS: Row = Row { of: "", none: "Automatic", code: "Color code", chart: false };
    pub const UNDERLINE: Row = Row { of: "Underline ", none: "Automatic", code: "Underline color code", chart: false };
    /// What is behind something.
    pub const GROUND: Row = Row { of: "", none: "No Color", code: "Color code", chart: true };
}

pub struct Inks {
    row: Row,
    /// The colours by their rows.
    palette: Vec<Vec<(String, Paint)>>,
    code: Entity<Field>,
    /// The colour that there is, unless there are several.
    now: Option<Option<Rgb>>,
    /// The one that was pressed, and what the box says since then.
    chosen: Option<Option<Paint>>,
    said: String,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for Inks {}

impl Focusable for Inks {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.code.focus_handle(cx)
    }
}

impl Inks {
    pub fn new(
        row: Row,
        now: Option<Option<Rgb>>,
        desk: &Entity<Desk>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let palette = desk.read(cx).session().borrow().snapshot().theme.palette();
        let code = cx.new(|cx| Field::new(row.code, if now.is_some() { row.none } else { "" }, w, cx));
        let watch = cx.subscribe(&code, |_, _, e: &Typed, cx| match e {
            Typed::Enter(_) => cx.emit(Confirmed),
            _ => cx.notify(),
        });
        let rows = if row.chart { 6 } else { 1 };
        let mut palette: Vec<Vec<_>> = (0..rows).map(|row| palette.iter().map(|c| c[row].clone()).collect()).collect();
        if row.chart {
            palette.push(STANDARD.map(|(name, c)| (name.to_string(), Paint::plain(c))).to_vec());
        }
        let mut out = Inks { row, palette, code, now, chosen: None, said: String::new(), _watch: watch };
        out.set(now, cx);
        out
    }

    /// Shows the colour that there is now, as if nothing was chosen.
    pub fn set(&mut self, now: Option<Option<Rgb>>, cx: &mut Context<Self>) {
        (self.now, self.chosen) = (now, None);
        self.say(now.flatten(), cx);
    }

    /// Chooses a colour, as pressing it does.
    pub fn choose(&mut self, paint: Option<Paint>, cx: &mut Context<Self>) {
        self.chosen = Some(paint);
        self.say(paint.map(|p| p.rgb), cx);
    }

    fn say(&mut self, c: Option<Rgb>, cx: &mut Context<Self>) {
        self.said = c.map_or(String::new(), hex);
        self.code.update(cx, |f, cx| f.set(&self.said, cx));
        cx.notify();
    }

    /// The colour that was asked for, if any, or what is wrong with it.
    pub fn changed(&self, cx: &App) -> Result<Option<Option<Paint>>, SharedString> {
        let text = self.code.read(cx).text().trim();
        match Rgb::hex(text) {
            _ if text == self.said => Ok(self.chosen),
            _ if text.is_empty() => Ok(Some(None)),
            Some(c) => Ok(Some(Some(Paint::plain(c)))),
            None => Err(format!("“{}” must be six digits from 0 to F, as in 1F3FA8.", self.row.code).into()),
        }
    }
}

impl Render for Inks {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let now = match self.changed(cx) {
            Ok(Some(paint)) => Some(paint.map(|p| p.rgb)),
            _ => self.now,
        };
        let now = now.map(|c| (c, self.chosen.flatten().filter(|p| Some(p.rgb) == c)));
        let ink = |i: usize, paint: Option<(String, Paint)>, cx: &mut Context<Self>| {
            let (name, paint) = paint.map_or((self.row.none.into(), None), |(n, p)| (n, Some(p)));
            let name = SharedString::from(format!("{}{name}", self.row.of));
            // Two of them may look the same. Then it is the one that was pressed.
            let same = |(c, pressed): (Option<Rgb>, Option<Paint>)| match pressed {
                Some(p) => paint == Some(p),
                None => c == paint.map(|p| p.rgb),
            };
            let (label, on) = (name.clone(), now.is_some_and(same));
            div()
                .id(("ink", i))
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .debug_selector(|| label.to_string())
                .tab_index(0)
                .size(px(26.0))
                .flex_none()
                .p(px(2.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if on { t.accent } else { gpui::transparent_black() })
                .hover(|s| s.border_color(t.chosen_edge))
                .focus_visible(|s| s.border_color(t.accent))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |f, _, _, cx| f.choose(paint, cx)))
                .child(match paint {
                    Some(p) => swatch(Some(p.rgb)).size_full(),
                    None => swatch(None)
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("palette", 14.0, t.text)),
                })
        };
        let code = framed(self.code.focus_handle(cx).is_focused(w)).child(self.code.clone());
        let code = div().w(px(92.0)).flex_none().child(code);
        if self.row.chart {
            let mut i = 0;
            let rows = self.palette.iter().map(|row| {
                let row = row.iter().map(|p| {
                    i += 1;
                    ink(i, Some(p.clone()), cx).w(px(46.0))
                });
                div().flex().justify_between().children(row.collect::<Vec<_>>())
            });
            let rows: Vec<_> = rows.collect();
            let none = div().flex().items_center().gap(px(8.0)).child(ink(0, None, cx)).child(self.row.none);
            return div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .children(rows)
                .child(div().mt(px(8.0)).flex().items_center().justify_between().child(none).child(code));
        }
        let all: Vec<_> = std::iter::once(None).chain(self.palette[0].iter().cloned().map(Some)).collect();
        let all: Vec<_> = all.into_iter().enumerate().map(|(i, p)| ink(i, p, cx)).collect();
        div().flex().items_center().justify_end().gap(px(2.0)).children(all).child(code.ml(px(6.0)))
    }
}
