//! The words that the user added to the dictionary: more of them, and fewer.
use crate::{
    amount::Confirmed,
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, button_if, text_box},
    rows::{Row, Rows},
    size::px,
    spelling::speller,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use std::collections::BTreeSet;

pub struct WordsForm {
    desk: Entity<Desk>,
    word: Entity<Field>,
    rows: Entity<Rows>,
    was: BTreeSet<String>,
    now: BTreeSet<String>,
    _watch: [Subscription; 3],
}

impl EventEmitter<Confirmed> for WordsForm {}

impl Focusable for WordsForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.word.focus_handle(cx)
    }
}

impl WordsForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let word = cx.new(|cx| Field::new("New word", "Kintamani", w, cx));
        let rows = cx.new(|cx| Rows::new("Your words", cx));
        let watch = [
            cx.subscribe(&word, |f, _, e: &Typed, cx| match e {
                // With nothing in the box, the key is for the dialog.
                Typed::Enter(_) if f.typed(cx).is_empty() => cx.emit(Confirmed),
                Typed::Enter(_) => f.add(cx),
                Typed::Changed(_) => cx.notify(),
                _ => {}
            }),
            cx.observe(&rows, |_, _, cx| cx.notify()),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        let was: BTreeSet<String> = speller(cx).own_words().into_iter().collect();
        let mut form = WordsForm { desk, word, rows, now: was.clone(), was, _watch: watch };
        form.list(None, cx);
        form
    }

    /// What is in the box. Whoever pastes a list of words means each.
    fn typed(&self, cx: &App) -> Vec<String> {
        self.word.read(cx).text().split_whitespace().map(String::from).collect()
    }

    fn list(&mut self, on: Option<usize>, cx: &mut Context<Self>) {
        let icon = Some(("book-bookmark", theme().amber));
        let row = |w: &String| Row { text: w.clone().into(), level: 0, icon, more: "".into() };
        let rows = self.now.iter().map(row).collect();
        let none = "There are no words of your own yet. Type one to add it.";
        self.rows.update(cx, |r, cx| r.fill(rows, on, none, cx));
        cx.notify();
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed(cx);
        self.now.extend(typed.iter().cloned());
        let on = typed.first().and_then(|t| self.now.iter().position(|w| w == t));
        self.word.update(cx, |f, cx| f.set("", cx));
        self.list(on, cx);
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.rows.read(cx).chosen() else { return };
        if let Some(word) = self.now.iter().nth(i).cloned() {
            self.now.remove(&word);
            self.list(self.now.len().checked_sub(1).map(|last| i.min(last)), cx);
        }
    }
}

impl Render for WordsForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (typed, some) = (!self.typed(cx).is_empty(), self.rows.read(cx).chosen().is_some());
        let add = button_if(typed, button("Add", false), cx.listener(|f, _, _, cx| f.add(cx)));
        let remove = button("Remove", false).text_color(theme().danger);
        let remove = button_if(some, remove, cx.listener(|f, _, _, cx| f.remove(cx)));
        let row = || div().flex().items_center().gap(px(8.0));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(row().child(text_box(&self.word, w, cx).flex_1()).child(add))
            .child(div().h(px(250.0)).child(self.rows.clone()))
            .child(row().child(remove))
    }
}

impl Form for Entity<WordsForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (420.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Save"
    }
    fn deed(&self, _: &App) -> Result<Option<Deed>, SharedString> {
        Ok(None)
    }
    fn keep(&self, cx: &mut App) {
        let f = self.read(cx);
        // A word that is still in the box is meant as well.
        let now: BTreeSet<String> = f.now.iter().cloned().chain(f.typed(cx)).collect();
        let but = |a: &BTreeSet<String>, b: &BTreeSet<String>| a.difference(b).cloned().collect::<Vec<_>>();
        let (new, gone) = (but(&now, &f.was), but(&f.was, &now));
        if !new.is_empty() || !gone.is_empty() {
            f.desk.clone().update(cx, |d, cx| d.change_words(&new, &gone, cx));
        }
    }
}
