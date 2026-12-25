//! Making a PDF file of the document, while the user goes on writing.
use crate::{
    act::Act,
    amount::{Amount, Confirmed, Measure},
    dialog::{Deed, Form},
    files::kind,
    kit::{card, line, pair, radio, segments, switch_line},
    size::px,
    window::Shell,
};
use gpui::{
    AnyElement, AnyView, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Subscription, Task, Window, div, prelude::*,
};
use std::path::PathBuf;
use write_session::{Error, MadePdf, PdfWishes, session_name};

/// Which pages go into the file.
#[derive(Clone, Copy, PartialEq)]
enum Pages {
    All,
    Current,
    Some,
}

const PAGES: [(&str, Pages); 3] =
    [("All Pages", Pages::All), ("Current Page", Pages::Current), ("Some Pages", Pages::Some)];

/// What can be said about a PDF file before it is made.
pub struct ExportForm {
    focus: FocusHandle,
    pages: Pages,
    /// The page in view, counted from 0.
    current: usize,
    first: Entity<Amount>,
    last: Entity<Amount>,
    bookmarks: bool,
    archive: bool,
    _watch: [Subscription; 2],
}

impl EventEmitter<Confirmed> for ExportForm {}

impl Focusable for ExportForm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ExportForm {
    pub fn new(current: usize, count: usize, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut page =
            |name, n: usize| cx.new(|cx| Amount::new(name, Measure::Count, (1.0, count as f32), Some(n as f32), w, cx));
        let (first, last) = (page("First page", 1), page("Last page", count));
        let done = |_: &mut Self, _: Entity<Amount>, _: &Confirmed, cx: &mut Context<Self>| cx.emit(Confirmed);
        let _watch = [cx.subscribe(&first, done), cx.subscribe(&last, done)];
        let PdfWishes { bookmarks, archive, .. } = PdfWishes::default();
        ExportForm { focus: cx.focus_handle(), pages: Pages::All, current, first, last, bookmarks, archive, _watch }
    }

    /// What the user asks for, or what is wrong with it.
    fn wishes(&self, cx: &App) -> Result<PdfWishes, SharedString> {
        let page = |a: &Entity<Amount>| a.read(cx).given(cx).map(|n| n as usize);
        let pages = match self.pages {
            Pages::All => PdfWishes::default().pages,
            Pages::Current => self.current..self.current + 1,
            Pages::Some => page(&self.first)? - 1..page(&self.last)?,
        };
        if pages.is_empty() {
            return Err("“Last page” must not come before “First page”.".into());
        }
        Ok(PdfWishes { pages, bookmarks: self.bookmarks, archive: self.archive })
    }

    fn switch(
        name: &'static str,
        meaning: &'static str,
        on: bool,
        of: fn(&mut Self) -> &mut bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let turn = cx.listener(move |f, _, _, cx| {
            let on = of(f);
            *on = !*on;
            cx.notify();
        });
        switch_line(name, meaning, Some(on)).on_click(turn).into_any_element()
    }
}

impl Render for ExportForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = PAGES.map(|(name, pages)| {
            let choose = cx.listener(move |f: &mut Self, _, _, cx| {
                f.pages = pages;
                cx.notify();
            });
            radio(name, self.pages == pages).h(px(28.0)).px(px(12.0)).on_click(choose).child(name)
        });
        let at = PAGES.iter().position(|p| p.1 == self.pages);
        let choice = segments("export-pages", at, parts.into(), w, cx).role(Role::RadioGroup).aria_label("Pages");
        let mut pages = vec![line("Pages", choice).into_any_element()];
        if self.pages == Pages::Some {
            let page = |name, a: &Entity<Amount>| line(name, div().w(px(84.0)).child(a.clone()));
            pages.push(pair(page("First page", &self.first), page("Last page", &self.last)).into_any_element());
        }
        let bookmarks = "Beside the pages in the reader, to jump to any heading.";
        let archive = "For files that have to look the same in many years.";
        div()
            .track_focus(&self.focus)
            // The usual file needs no choice at all.
            .on_key_down(cx.listener(|f, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "enter" && f.focus.is_focused(w) {
                    cx.emit(Confirmed);
                }
            }))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(card(None, pages))
            .child(card(
                None,
                vec![
                    Self::switch("Bookmarks from headings", bookmarks, self.bookmarks, |f| &mut f.bookmarks, cx),
                    Self::switch("Archive file (PDF/A)", archive, self.archive, |f| &mut f.archive, cx),
                ],
            ))
    }
}

impl Form for Entity<ExportForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (460.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Export"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        self.read(cx).wishes(cx).map(|w| Some(Deed::Then(Act::ExportAs(w))))
    }
}

/// A file that is being made.
pub(crate) struct Exporting {
    _work: Task<()>,
    /// Whether the window is to close after that.
    pub close: bool,
}

/// A file that was made, until the user has seen that.
pub(crate) struct Exported {
    pub path: PathBuf,
    pub text: SharedString,
    /// Whether it is just as the user wanted it.
    whole: bool,
}

impl Exported {
    fn new(path: PathBuf, made: &MadePdf) -> Self {
        let mut text = format!("“{}” is ready.", session_name(&path));
        let mut missing: Vec<&str> = vec![];
        for name in made.left_out.iter().filter(|n| !n.is_empty()) {
            if !missing.contains(&name.as_str()) {
                missing.push(name);
            }
        }
        if !missing.is_empty() {
            text += &format!(" It has gray boxes for what Write cannot draw yet: {}.", missing.join(", "));
        }
        if !made.drawn.is_empty() {
            text += &format!(
                " Some fonts could not be put into it: {}. Their letters are drawn, so not every program can search them.",
                made.drawn.join(", ")
            );
        }
        if let Some(why) = &made.not_archive {
            text += &format!(" It does not follow the rules for archives (PDF/A). {why}");
        }
        let whole = missing.is_empty() && made.drawn.is_empty() && made.not_archive.is_none();
        Exported { path, text: text.into(), whole }
    }
}

impl Shell {
    /// What the user is told about the file that was made last.
    pub fn notice(&self) -> Option<&SharedString> {
        self.exported.as_ref().map(|e| &e.text)
    }

    pub(crate) fn make_pdf(&mut self, to: PathBuf, wishes: PdfWishes, w: &mut Window, cx: &mut Context<Self>) {
        let Some(making) = self.session(cx, |s| s.pdf(wishes)) else { return };
        let path = to.clone();
        let work = cx.background_spawn(async move { making.save(&path) });
        let _work = cx.spawn_in(w, async move |me, cx| {
            let made = work.await;
            let _ = me.update_in(cx, |me, w, cx| me.finish_pdf(to, made, w, cx));
        });
        (self.exporting, self.exported, self.problem) = (Some(Exporting { _work, close: false }), None, None);
        cx.notify();
    }

    fn finish_pdf(&mut self, path: PathBuf, made: Result<MadePdf, Error>, w: &mut Window, cx: &mut Context<Self>) {
        let close = self.exporting.take().is_some_and(|e| e.close);
        cx.notify();
        match made {
            Ok(made) => {
                let exported = Exported::new(path, &made);
                let whole = exported.whole;
                self.exported = Some(exported);
                // A window that closes could not tell what is wrong with the file.
                if close && whole && self.may_close(w, cx) {
                    w.remove_window();
                }
            }
            Err(e) => {
                log::error!("exporting: {}", kind(&e));
                self.problem = Some(e.to_string().into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_that_are_not_in_the_file() {
        let drawn = ["Runic", "Script"].map(String::from).to_vec();
        let made = MadePdf { bytes: vec![], left_out: vec![], drawn, not_archive: None };
        let e = Exported::new("/x/a.pdf".into(), &made);
        assert_eq!(
            (&*e.text, e.whole),
            (
                "“a.pdf” is ready. Some fonts could not be put into it: Runic, Script. \
                 Their letters are drawn, so not every program can search them.",
                false
            )
        );
    }
}
