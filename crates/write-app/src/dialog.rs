//! Forms that lie over the window until they are filled in or left.
use crate::{
    act::Act,
    amount::{Amount, Confirmed, Measure},
    desk::Desk,
    kit::{button, card, line, segments, strong},
    para_form::{ParaForm, Part},
    size::px,
    style_form::{Rebased, StyleForm},
    theme::{floating, theme},
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, PathPromptOptions,
    Render, Role, SharedString, Subscription, Window, div, prelude::*,
};
use std::rc::Rc;
use write_doc::StyleDraft;
use write_session::{Error, Session};

/// The form is done with.
pub struct Closed {
    /// Whether something came of it.
    pub done: bool,
    /// What the window has to do next.
    pub then: Option<Act>,
}

/// What a dialog does in the end.
pub enum Deed {
    /// It changes the document.
    Change(Change),
    /// It goes on with something else.
    Then(Act),
}

type Change = Box<dyn FnOnce(&mut Session) -> Result<(), Error>>;

impl Deed {
    pub fn change(f: impl FnOnce(&mut Session) -> Result<(), Error> + 'static) -> Self {
        Deed::Change(Box::new(f))
    }
}

/// Something to fill in, for a dialog to show.
pub trait Form {
    fn tabs(&self, _cx: &App) -> &'static [&'static str] {
        &[]
    }
    fn turn_to(&self, _tab: usize, _cx: &mut App) {}
    fn view(&self) -> AnyView;
    /// How large it is. A dialog keeps its size while its tabs change.
    fn size(&self) -> (f32, Option<f32>);
    /// Whether its parts scroll by themselves where the window is too low for all of it.
    fn scrolls(&self) -> bool {
        false
    }
    /// What its main button is called.
    fn verb(&self, _cx: &App) -> &'static str {
        "Done"
    }
    /// What the user asks for, if anything, or what is wrong with it.
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString>;
    /// Keeps what was chosen for the next time, once that is done.
    fn keep(&self, _cx: &mut App) {}
    /// Whether it does everything at once, so that there is nothing to give up.
    fn at_once(&self) -> bool {
        false
    }
    /// The dialog that it was opened from, which comes back after it.
    fn back(&self, _cx: &App) -> Option<Act> {
        None
    }
}

/// What a dialog shows below its title, one at a time.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Style,
    Para(Part),
    /// A tab of another form.
    Of(usize),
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
    /// A dialog is about a paragraph, about a style, which has both, or about something else.
    para: Option<Entity<ParaForm>>,
    style: Option<Entity<StyleForm>>,
    form: Option<Rc<dyn Form>>,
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
            form: None,
            wrong: None,
            watch: vec![],
        }
    }

    /// For the selected paragraphs, opened at one of its pages.
    pub fn paragraph(
        desk: Entity<Desk>,
        page: usize,
        measure: Measure,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let look = desk.read(cx).session().borrow().look();
        let mut out = Self::new("Paragraph".into(), PARA[page].1, desk, measure, cx);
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

    /// For anything that has a form of its own, opened at one of its tabs.
    pub fn of<F>(
        title: &'static str,
        form: Entity<F>,
        tab: usize,
        desk: Entity<Desk>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self
    where
        F: Focusable + EventEmitter<Confirmed>,
        Entity<F>: Form,
    {
        let mut out = Self::new(title.into(), Page::Of(tab), desk, Measure::Count, cx);
        form.turn_to(tab, cx);
        w.focus(&form.focus_handle(cx), cx);
        out.watch.push(cx.subscribe_in(&form, w, |d, _, _: &Confirmed, w, cx| d.done(w, cx)));
        out.form = Some(Rc::new(form));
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

    /// The dialog that comes back after this one.
    pub fn back(&self, cx: &App) -> Option<Act> {
        self.form.as_ref()?.back(cx)
    }

    /// Does what the form says and closes it, or tells what is wrong.
    fn done(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        match self.apply(cx) {
            Ok(then) => {
                self.form.iter().for_each(|f| f.keep(cx));
                cx.emit(Closed { done: true, then: then.or_else(|| self.back(cx)) })
            }
            Err(wrong) => self.wrong = Some(wrong),
        }
        cx.notify();
    }

    /// Changes the document, and gives what there is to do besides.
    fn apply(&self, cx: &mut Context<Self>) -> Result<Option<Act>, SharedString> {
        let paras = self.para.as_ref().map_or(Ok(vec![]), |p| p.read(cx).changes(cx))?;
        let deed = self.form.as_ref().map_or(Ok(None), |f| f.deed(cx))?;
        let deed = match deed {
            Some(Deed::Then(act)) => return Ok(Some(act)),
            Some(Deed::Change(f)) => Some(f),
            None => None,
        };
        let draft = self.style.as_ref().map(|s| s.read(cx).draft(cx));
        if draft.is_none() && deed.is_none() && paras.is_empty() {
            return Ok(None);
        }
        let done = self.desk.update(cx, |d, cx| {
            d.show(true, cx, |s| match (draft, deed) {
                (Some(mut draft), _) => {
                    let formats = s.layout().formats.clone();
                    paras.iter().for_each(|c| draft.change_para(&formats, c));
                    // A new style is there to be used.
                    s.keep_style(&draft, draft.id.is_none())
                }
                (None, Some(deed)) => deed(s),
                (None, None) => s.format_paras(&paras),
            })
        });
        done.map(|_| None).map_err(|e| e.to_string().into())
    }
}

/// The number that a list begins with here.
pub struct StartForm {
    start: Entity<Amount>,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for StartForm {}

impl StartForm {
    pub fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let start = cx.new(|cx| Amount::new("Start at", Measure::Count, (0.0, 32767.0), Some(1.0), w, cx));
        let watch = cx.subscribe(&start, |_, _, _: &Confirmed, cx| cx.emit(Confirmed));
        StartForm { start, _watch: watch }
    }
}

impl Focusable for StartForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.start.focus_handle(cx)
    }
}

impl Render for StartForm {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card(None, vec![line("Start at", self.start.clone()).into_any_element()])
    }
}

impl Form for Entity<StartForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (320.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let n = self.read(cx).start.read(cx).changed(cx)?.unwrap_or(1.0) as i32;
        Ok(Some(Deed::change(move |s| s.restart_numbers(n))))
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
        let form = self.form.as_ref();
        pages.extend(form.iter().flat_map(|f| f.tabs(cx)).enumerate().map(|(i, name)| (*name, Page::Of(i))));
        let (wide, high) = form.map_or((580.0, Some(496.0)), |f| f.size());
        let at = pages.iter().position(|(_, page)| self.page == *page);
        let several = pages.len() > 1;
        let tab = |(name, page): (&'static str, Page)| {
            div()
                .id(name)
                .role(Role::Tab)
                .aria_label(name)
                .aria_selected(self.page == page)
                .debug_selector(|| name.to_string())
                .tab_index(0)
                .px(px(16.0))
                .py(px(5.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .when(self.page != page, |d| d.hover(|s| s.bg(t.hover)))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |d, _, _, cx| {
                    d.page = page;
                    match (page, &d.para, d.form.clone()) {
                        (Page::Para(part), Some(p), _) => p.update(cx, |p, cx| p.turn_to(part, cx)),
                        (Page::Of(tab), _, Some(f)) => f.turn_to(tab, cx),
                        _ => {}
                    }
                    cx.notify();
                }))
                .child(name)
        };
        let parts = pages.into_iter().map(tab).collect();
        let tabs = segments("dialog-tabs", at, parts, w, cx).role(Role::TabList);
        let body = match self.page {
            Page::Style => div().children(self.style.clone()),
            Page::Para(_) => div().children(self.para.clone()),
            Page::Of(_) => {
                let own = form.is_some_and(|f| f.scrolls());
                div().when(own, |d| d.h_full()).children(form.map(|f| f.view()))
            }
        };
        let side = || div().flex_1().flex();
        let cancel = (!form.is_some_and(|f| f.at_once())).then(|| {
            button("Cancel", false)
                .on_click(cx.listener(|d, _, _, cx| cx.emit(Closed { done: false, then: d.back(cx) })))
        });
        let done = button(form.map_or("Done", |f| f.verb(cx)), true).on_click(cx.listener(|d, _, w, cx| d.done(w, cx)));
        let most = (w.viewport_size().height - px(260.0)).max(px(160.0));
        div()
            .id("dialog")
            .role(Role::Dialog)
            .aria_label(self.title.clone())
            .track_focus(&self.focus)
            .occlude()
            .w(px(wide))
            .pt(px(14.0))
            .pb(px(18.0))
            .rounded(px(30.0))
            .bg(t.sheet)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(side().children(cancel))
                    .child(strong(div()).text_size(px(16.0)).line_height(px(22.0)).truncate().child(self.title.clone()))
                    .child(side().justify_end().child(done)),
            )
            .when(several, |d| d.child(div().flex().justify_center().child(tabs)))
            .child(
                div()
                    .id("page")
                    .px(px(18.0))
                    .when_some(high, |d, high| d.h(px(high).min(most)))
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
                    .px(px(32.0))
                    .text_color(t.danger)
                    .child(wrong)
            }))
    }
}

/// Lets the user choose a file, and hands over what is in it or why that cannot be had. `verb` is on the button.
pub fn ask_for_file<T: 'static>(
    verb: &'static str,
    cx: &mut Context<T>,
    then: impl FnOnce(&mut T, Result<Vec<u8>, String>, &mut Context<T>) + 'static,
) {
    let wants = PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(verb.into()) };
    let answer = cx.prompt_for_paths(wants);
    cx.spawn(async move |me, cx| {
        let file = match answer.await {
            Ok(Ok(Some(paths))) => match paths.first() {
                Some(path) => std::fs::read(path).map_err(|e| format!("The file could not be read: {e}.")),
                None => return,
            },
            Ok(Err(e)) => {
                log::error!("no window for choosing a file: {e:#}");
                Err("The window for choosing a file could not be shown.".into())
            }
            _ => return,
        };
        let _ = me.update(cx, |me, cx| then(me, file, cx));
    })
    .detach();
}
