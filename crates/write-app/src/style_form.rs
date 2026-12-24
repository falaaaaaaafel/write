//! Boxes for the name of a style, what it builds on, and its letters.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving},
    desk::Desk,
    field::{Field, Typed},
    home::{dressed, font_choices, hex, read_size, size_name, style_name, swatch, typeface},
    kit::{card, framed, icon, line},
    theme::theme,
};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role, SharedString,
    Subscription, Toggled, Window, div, prelude::*, px,
};
use std::sync::Arc;
use write_doc::{
    CharChange, SIZES, StyleDraft,
    format::{Align, CharFormat, ParaFormat, Rgb, StyleKind},
    theme::Paint,
};
use write_session::{Look, Toggle};

/// Another style was chosen to build on, so that everything may look different.
pub struct Rebased;

type Id = Option<Arc<str>>;

pub struct StyleForm {
    desk: Entity<Desk>,
    /// The style as it is without what the boxes for its letters say.
    draft: StyleDraft,
    name: Entity<Field>,
    /// The styles that this one can build on, and those that can follow it.
    bases: Vec<(SharedString, Id)>,
    nexts: Vec<(SharedString, Id)>,
    based_on: Entity<Combo>,
    next: Entity<Combo>,
    font: Entity<Combo>,
    size: Entity<Combo>,
    hex: Entity<Field>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for StyleForm {}
impl EventEmitter<Rebased> for StyleForm {}

impl Focusable for StyleForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

const TOGGLES: [(&str, &str, Toggle); 4] = [
    ("text-b", "Bold", Toggle::Bold),
    ("text-italic", "Italic", Toggle::Italic),
    ("text-underline", "Underline", Toggle::Underline),
    ("text-strikethrough", "Strikethrough", Toggle::Strike),
];

fn named(id: &Id, all: &[(SharedString, Id)]) -> SharedString {
    all.iter().find(|s| s.1 == *id).or(all.first()).map_or("".into(), |s| s.0.clone())
}

impl StyleForm {
    pub fn new(draft: StyleDraft, desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = desk.read(cx).session().clone();
        let (bases, nexts, look) = {
            let s = session.borrow();
            let all = s.styles();
            let same = all.iter().filter(|c| c.draft.id.is_some() && c.draft.kind == draft.kind);
            let others = same.filter(|c| c.draft.id != draft.id);
            let entry = |c: &write_session::StyleChoice| (style_name(&c.draft.name), c.draft.id.clone());
            // A style that builds on this one cannot be what this one builds on.
            let loops = |id: &Id| {
                let (from, to) = (id.as_deref(), draft.id.as_deref());
                from.zip(to).is_some_and(|(from, to)| write_doc::leads_to(s.snapshot(), from, to))
            };
            let first = |name: &'static str| std::iter::once((SharedString::from(name), None));
            let nexts: Vec<_> = first("The same style").chain(others.clone().map(entry)).collect();
            let bases: Vec<_> = first("No style").chain(others.filter(|c| !loops(&c.draft.id)).map(entry)).collect();
            (bases, nexts, draft.look(&s.layout().formats).1)
        };
        let name = cx.new(|cx| {
            let mut f = Field::new("Name", "Name of the style", w, cx);
            f.set(&style_name(&draft.name), cx);
            f
        });
        let hex_box = cx.new(|cx| Field::new("Color code", "Automatic", w, cx));
        let mut choice = |name, options: Vec<SharedString>, free, value: SharedString| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options, free, Leaving::Keeps, w, cx);
                c.set(value, w, cx);
                c
            })
        };
        let names = |all: &[(SharedString, Id)]| all.iter().map(|s| s.0.clone()).collect::<Vec<_>>();
        let based_on = choice("Based on", names(&bases), false, named(&draft.based_on, &bases));
        let next = choice("Style of the next paragraph", names(&nexts), false, named(&draft.next, &nexts));
        let font = choice("Font", vec![], true, look.ascii.to_string().into());
        let sizes = SIZES.iter().map(|s| size_name(*s).into()).collect();
        let size = choice("Font Size", sizes, true, size_name(look.size).into());
        let (fonts, face) = font_choices(&desk, cx);
        font.update(cx, |c, _| c.offer(fonts, Some(face)));

        let mut watch = vec![
            cx.subscribe(&name, |_, _, e: &Typed, cx| {
                if let Typed::Enter(_) = e {
                    cx.emit(Confirmed);
                }
            }),
            cx.subscribe(&hex_box, |_, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => cx.notify(),
            }),
            cx.observe(&based_on, |f, c, cx| {
                let name = c.read(cx).value(cx);
                let id = f.bases.iter().find(|b| b.0 == name).and_then(|b| b.1.clone());
                if id != f.draft.based_on {
                    f.draft = f.with_letters(cx);
                    f.draft.based_on = id;
                    cx.emit(Rebased);
                }
            }),
            cx.observe(&font, |_, _, cx| cx.notify()),
            cx.observe(&size, |_, _, cx| cx.notify()),
        ];
        for c in [&based_on, &next, &font, &size] {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        let mut out =
            StyleForm { desk, draft, name, bases, nexts, based_on, next, font, size, hex: hex_box, _watch: watch };
        out.show(w, cx);
        out
    }

    pub fn is_for_paragraphs(&self) -> bool {
        self.draft.kind == StyleKind::Paragraph
    }

    /// The style with everything that the boxes of this form say.
    pub fn draft(&self, cx: &App) -> StyleDraft {
        let mut d = self.with_letters(cx);
        let name = self.name.read(cx).text().trim();
        // The name as files write it stays when only that differs.
        if !name.eq_ignore_ascii_case(&d.name) {
            d.name = name.into();
        }
        let next = self.next.read(cx).value(cx);
        d.next = self.nexts.iter().find(|n| n.0 == next).and_then(|n| n.1.clone());
        d
    }

    /// Takes over a style that was changed elsewhere, and shows it.
    pub fn set_draft(&mut self, draft: StyleDraft, w: &Window, cx: &mut Context<Self>) {
        self.draft = draft;
        self.show(w, cx);
    }

    fn look(&self, d: &StyleDraft, cx: &App) -> (ParaFormat, CharFormat) {
        d.look(&self.desk.read(cx).session().borrow().layout().formats)
    }

    /// How a paragraph with this style looks.
    pub fn para_look(&self, cx: &App) -> Look {
        let (para, letters) = self.look(&self.draft, cx);
        Look::of(para, letters)
    }

    fn with_letters(&self, cx: &App) -> StyleDraft {
        let mut d = self.draft.clone();
        let look = self.look(&d, cx).1;
        let font = self.font.read(cx).value(cx);
        if !font.is_empty() && *font != *look.ascii {
            self.change(&mut d, &CharChange::Font(font.to_string().into()), cx);
        }
        if let Some(size) = read_size(&self.size.read(cx).value(cx)).filter(|s| (s - look.size).abs() > 0.01) {
            self.change(&mut d, &CharChange::Size(size), cx);
        }
        let code = self.hex.read(cx).text().trim();
        let paint = Rgb::hex(code).map(Paint::plain);
        if (paint.is_some() || code.is_empty()) && paint.map(|p| p.rgb) != look.color {
            self.change(&mut d, &CharChange::Color(paint), cx);
        }
        d
    }

    fn change(&self, d: &mut StyleDraft, c: &CharChange, cx: &App) {
        d.change_run(&self.desk.read(cx).session().borrow().layout().formats, c);
    }

    /// Applies something that was pressed.
    fn press(&mut self, c: &CharChange, w: &Window, cx: &mut Context<Self>) {
        let mut d = self.with_letters(cx);
        self.change(&mut d, c, cx);
        self.draft = d;
        self.show(w, cx);
    }

    /// Lets the boxes show what the style has.
    fn show(&mut self, w: &Window, cx: &mut Context<Self>) {
        let look = self.look(&self.draft, cx).1;
        self.font.update(cx, |c, cx| c.set(look.ascii.to_string().into(), w, cx));
        self.size.update(cx, |c, cx| c.set(size_name(look.size).into(), w, cx));
        self.hex.update(cx, |f, cx| f.set(&look.color.map_or(String::new(), hex), cx));
        cx.notify();
    }
}

impl Render for StyleForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let (para, letters) = self.look(&self.with_letters(cx), cx);
        let (palette, face) = {
            let s = self.desk.read(cx).session().borrow();
            (s.snapshot().theme.palette(), typeface(&s, &letters.ascii))
        };
        let toggles = TOGGLES.map(|(image, name, what)| {
            let on = what.of(&letters);
            div()
                .id(name)
                .role(Role::Button)
                .aria_label(name)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .debug_selector(|| name.to_string())
                .tab_index(0)
                .size(px(30.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(gpui::transparent_black())
                .when(on, |d| d.bg(t.chosen))
                .when(!on, |d| d.hover(|s| s.bg(t.hover)))
                .focus_visible(|s| s.border_color(t.accent))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |f, _, w, cx| f.press(&what.change(!on), w, cx)))
                .child(icon(image, 18.0, if on { t.accent } else { t.text }))
        });
        let ink = |i: usize, paint: Option<(String, Paint)>, cx: &mut Context<Self>| {
            let (name, paint) = paint.map_or(("Automatic".into(), None), |(n, p)| (SharedString::from(n), Some(p)));
            let (label, on) = (name.clone(), letters.color == paint.map(|p| p.rgb));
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
                .on_click(cx.listener(move |f, _, w, cx| f.press(&CharChange::Color(paint), w, cx)))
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
        let inks: Vec<_> = std::iter::once(None)
            .chain(palette.iter().map(|c| Some(c[0].clone())))
            .enumerate()
            .map(|(i, p)| ink(i, p, cx))
            .collect();
        let size = (letters.size * 4.0 / 3.0).clamp(10.0, 26.0);
        let sample = dressed(&letters, face, size)
            .whitespace_normal()
            .pl(px(para.left.clamp(0.0, 240.0)))
            .pr(px(para.right.clamp(0.0, 240.0)))
            .map(|d| match para.align {
                Align::Center => d.text_center(),
                Align::Right => d.text_right(),
                _ => d,
            })
            .child("The tide comes in twice a day and leaves the shore a little different.");
        let field = |f: &Entity<Field>, w: &Window, cx: &App| framed(f.focus_handle(cx).is_focused(w)).child(f.clone());
        let choice = |name, wide, c: &Entity<Combo>| line(name, div().w(px(wide)).child(c.clone())).into_any_element();
        let mut names = vec![
            line("Name", div().w(px(300.0)).child(field(&self.name, w, cx))).into_any_element(),
            choice("Based on", 300.0, &self.based_on),
        ];
        if self.is_for_paragraphs() {
            names.push(choice("Style of the next paragraph", 300.0, &self.next));
        }
        let end = || div().flex().items_center().justify_end();
        let letters = vec![
            line(
                "Font",
                end()
                    .gap(px(8.0))
                    .child(div().w(px(218.0)).child(self.font.clone()))
                    .child(div().w(px(74.0)).child(self.size.clone())),
            )
            .into_any_element(),
            line("Emphasis", end().gap(px(2.0)).children(toggles)).into_any_element(),
            line(
                "Color",
                end().gap(px(2.0)).children(inks).child(div().w(px(96.0)).ml(px(6.0)).child(field(&self.hex, w, cx))),
            )
            .into_any_element(),
        ];
        div().flex().flex_col().gap(px(12.0)).child(card(None, names)).child(card(Some("Letters"), letters)).child(
            div()
                .id("sample")
                .role(Role::Image)
                .aria_label("Preview of the style")
                .h(px(188.0))
                .p(px(16.0))
                .rounded(px(16.0))
                .bg(t.surface)
                .overflow_hidden()
                .child(sample),
        )
    }
}
