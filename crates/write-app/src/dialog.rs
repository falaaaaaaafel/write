//! Forms that lie over the window until they are filled in or left.
use crate::{
    amount::{Amount, Confirmed, Measure},
    desk::Desk,
    kit::{button, labelled, strong},
    para_form::{ParaForm, Part},
    style_form::{Rebased, StyleForm},
    theme::{floating, theme},
};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role, SharedString,
    Subscription, Window, div, prelude::*, px,
};
use write_doc::StyleDraft;

/// The form is done with, whether something came of it or not.
pub struct Closed;

/// What a dialog shows below its title, one at a time.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Style,
    Para(Part),
    Start,
}

const PARA: [(&str, Page); 3] = [
    ("Indents and Spacing", Page::Para(Part::Spacing)),
    ("Line and Page Breaks", Page::Para(Part::Breaks)),
    ("Tabs", Page::Para(Part::Tabs)),
];

pub struct Dialog {
    desk: Entity<Desk>,
    measure: Measure,
    focus: FocusHandle,
    title: SharedString,
    page: Page,
    /// Some dialogs are about a paragraph, some about a style, which has both, and some about a number.
    para: Option<Entity<ParaForm>>,
    style: Option<Entity<StyleForm>>,
    start: Option<Entity<Amount>>,
    wrong: Option<SharedString>,
    watch: Vec<Subscription>,
}

impl EventEmitter<Closed> for Dialog {}

impl Focusable for Dialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dialog {
    fn new(title: SharedString, page: Page, desk: Entity<Desk>, measure: Measure, cx: &mut Context<Self>) -> Self {
        Dialog {
            desk,
            measure,
            focus: cx.focus_handle(),
            title,
            page,
            para: None,
            style: None,
            start: None,
            wrong: None,
            watch: vec![],
        }
    }

    /// For the selected paragraphs.
    pub fn paragraph(desk: Entity<Desk>, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let look = desk.read(cx).session().borrow().look();
        let mut out = Self::new("Paragraph".into(), PARA[0].1, desk, measure, cx);
        out.about_para(&look, w, cx);
        if let Some(p) = &out.para {
            w.focus(&p.focus_handle(cx), cx);
        }
        out
    }

    /// For a new style, or for one that there is.
    pub fn style(
        draft: StyleDraft,
        title: SharedString,
        desk: Entity<Desk>,
        measure: Measure,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut out = Self::new(title, Page::Style, desk.clone(), measure, cx);
        let form = cx.new(|cx| StyleForm::new(draft, desk, w, cx));
        w.focus(&form.focus_handle(cx), cx);
        out.watch.push(cx.subscribe_in(&form, w, |d, _, _: &Confirmed, w, cx| d.done(w, cx)));
        out.watch.push(cx.subscribe_in(&form, w, |d, _, _: &Rebased, w, cx| d.rebase(w, cx)));
        if form.read(cx).is_for_paragraphs() {
            let look = form.read(cx).para_look(cx);
            out.about_para(&look, w, cx);
        }
        out.style = Some(form);
        out
    }

    /// For the number that a list begins with here.
    pub fn numbers(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut out = Self::new("Set Numbering Value".into(), Page::Start, desk, Measure::Count, cx);
        let start = cx.new(|cx| Amount::new("Start at", Measure::Count, (0.0, 32767.0), Some(1.0), w, cx));
        w.focus(&start.focus_handle(cx), cx);
        out.watch.push(cx.subscribe_in(&start, w, |d, _, _: &Confirmed, w, cx| d.done(w, cx)));
        out.start = Some(start);
        out
    }

    fn about_para(&mut self, look: &write_session::Look, w: &mut Window, cx: &mut Context<Self>) {
        let measure = self.measure;
        let form = cx.new(|cx| ParaForm::new(look, measure, w, cx));
        self.watch.push(cx.subscribe_in(&form, w, |d, _, _: &Confirmed, w, cx| d.done(w, cx)));
        self.para = Some(form);
    }

    /// Shows the style again as it is on top of another one.
    fn rebase(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(style) = self.style.clone() else { return };
        // What was said about the paragraph before belongs to the style already.
        let mut draft = style.read(cx).draft(cx);
        if let Ok(changes) = self.para.as_ref().map_or(Ok(vec![]), |p| p.read(cx).changes(cx)) {
            let formats = self.desk.read(cx).session().borrow().layout().formats.clone();
            changes.iter().for_each(|c| draft.change_para(&formats, c));
        }
        style.update(cx, |s, cx| s.set_draft(draft, w, cx));
        if self.para.is_some() {
            let look = style.read(cx).para_look(cx);
            self.about_para(&look, w, cx);
        }
        cx.notify();
    }

    /// Leads the focus through the dialog and not out of it.
    pub fn step(me: &Entity<Self>, back: bool, w: &mut Window, cx: &mut App) {
        let whole = me.focus_handle(cx);
        for _ in 0..1000 {
            if back {
                w.focus_prev(cx)
            } else {
                w.focus_next(cx)
            }
            if whole.contains_focused(w, cx) {
                return;
            }
        }
    }

    /// Does what the form says and closes it, or tells what is wrong.
    fn done(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        match self.apply(cx) {
            Ok(()) => cx.emit(Closed),
            Err(wrong) => self.wrong = Some(wrong),
        }
        cx.notify();
    }

    fn apply(&self, cx: &mut Context<Self>) -> Result<(), SharedString> {
        let paras = self.para.as_ref().map_or(Ok(vec![]), |p| p.read(cx).changes(cx))?;
        let start = self.start.as_ref().map(|a| a.read(cx).changed(cx)).transpose()?;
        let start = start.map(|n| n.unwrap_or(1.0) as i32);
        let draft = self.style.as_ref().map(|s| s.read(cx).draft(cx));
        let done = self.desk.update(cx, |d, cx| {
            d.show(true, cx, |s| match (draft, start) {
                (Some(mut draft), _) => {
                    let formats = s.layout().formats.clone();
                    paras.iter().for_each(|c| draft.change_para(&formats, c));
                    // A new style is there to be used.
                    s.keep_style(&draft, draft.id.is_none())
                }
                (None, Some(n)) => s.restart_numbers(n),
                (None, None) if paras.is_empty() => Ok(()),
                (None, None) => s.format_paras(&paras),
            })
        });
        done.map_err(|e| e.to_string().into())
    }
}

impl Render for Dialog {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let mut pages = Vec::new();
        if self.para.is_some() {
            pages.extend(self.style.is_some().then_some(("Style", Page::Style)));
            pages.extend(PARA);
        }
        let tabs = pages.into_iter().map(|(name, page)| {
            let on = self.page == page;
            div()
                .id(name)
                .role(Role::Tab)
                .aria_label(name)
                .aria_selected(on)
                .debug_selector(|| name.to_string())
                .tab_index(0)
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(9.0))
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(t.accent))
                .when(on, |d| d.bg(t.chosen).text_color(t.accent).font_weight(gpui::FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(t.quiet).hover(|s| s.bg(t.hover)))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |d, _, _, cx| {
                    d.page = page;
                    if let (Page::Para(part), Some(p)) = (page, &d.para) {
                        p.update(cx, |p, cx| p.turn_to(part, cx));
                    }
                    cx.notify();
                }))
                .child(name)
        });
        let body = match self.page {
            Page::Style => div().children(self.style.clone()),
            Page::Para(_) => div().children(self.para.clone()),
            Page::Start => div().flex().children(self.start.clone().map(|a| labelled("Start at", a))),
        };
        let small = self.page == Page::Start;
        let most = (w.viewport_size().height - px(260.0)).max(px(160.0));
        div()
            .id("dialog")
            .role(Role::Dialog)
            .aria_label(self.title.clone())
            .track_focus(&self.focus)
            .occlude()
            .w(px(if small { 320.0 } else { 580.0 }))
            .py(px(20.0))
            .rounded(px(18.0))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(strong(div()).px(px(22.0)).text_size(px(16.0)).line_height(px(22.0)).child(self.title.clone()))
            .child(div().id("pages").role(Role::TabList).px(px(14.0)).flex().gap(px(2.0)).children(tabs))
            .child(
                div()
                    .id("page")
                    .px(px(22.0))
                    .py(px(2.0))
                    .when(!small, |d| d.h(px(400.0)))
                    .max_h(most)
                    .overflow_y_scroll()
                    .child(body),
            )
            .children(self.wrong.clone().map(|wrong| {
                div()
                    .id("wrong")
                    .role(Role::Alert)
                    .aria_label(wrong.clone())
                    .debug_selector(|| "wrong".into())
                    .px(px(22.0))
                    .text_color(t.danger)
                    .child(wrong)
            }))
            .child(
                div()
                    .px(px(22.0))
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(button("OK", true).on_click(cx.listener(|d, _, w, cx| d.done(w, cx))))
                    .child(button("Cancel", false).on_click(cx.listener(|_, _, _, cx| cx.emit(Closed)))),
            )
    }
}
