//! The bookmarks of the document: naming what is selected, and going to what has a name.
use crate::{
    amount::Confirmed,
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, card, framed, line, radio, segments, switch_line},
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*,
};

const ORDERS: [&str; 2] = ["Name", "Place"];

pub struct BookmarkForm {
    desk: Entity<Desk>,
    name: Entity<Field>,
    rows: Entity<Rows>,
    /// The names in the order in which they are shown.
    names: Vec<String>,
    by_place: bool,
    /// Also those that programs make for themselves.
    hidden: bool,
    /// Where to go in the end.
    go: Option<String>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for BookmarkForm {}

impl Focusable for BookmarkForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl BookmarkForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| Field::new("Bookmark name", "Conclusion", w, cx));
        let rows = cx.new(|cx| Rows::new("Bookmarks", cx));
        let watch = vec![
            cx.subscribe(&name, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Changed(_) => f.name_typed(cx),
                _ => {}
            }),
            cx.subscribe(&rows, |f, _, _: &Chose, cx| f.take_name(cx)),
            cx.subscribe(&rows, |f, _, _: &Confirmed, cx| f.go(cx)),
        ];
        let mut form =
            BookmarkForm { desk, name, rows, names: vec![], by_place: false, hidden: false, go: None, _watch: watch };
        form.list(cx);
        form
    }

    fn list(&mut self, cx: &mut Context<Self>) {
        let chosen = self.chosen(cx);
        let all: Vec<(String, SharedString)> = {
            let s = self.desk.read(cx).session().borrow();
            let page = |at| s.layout().page_at(at).map_or("".into(), |p| format!("Page {}", p.page + 1).into());
            let seen = s.bookmarks().into_iter().filter(|b| self.hidden || !b.name.starts_with('_'));
            seen.map(|b| (b.name, page(b.range.start))).collect()
        };
        let mut all = all;
        if !self.by_place {
            all.sort_by_key(|b| b.0.to_lowercase());
        }
        self.names = all.iter().map(|b| b.0.clone()).collect();
        let icon = Some(("bookmark-simple", theme().violet));
        let rows = all.into_iter().map(|(name, more)| Row { text: name.into(), level: 0, icon, more }).collect();
        let on = chosen.and_then(|c| self.names.iter().position(|n| *n == c));
        let none = "There are no bookmarks yet. Type a name to give one to what is selected.";
        self.rows.update(cx, |r, cx| r.fill(rows, on, none, cx));
        cx.notify();
    }

    fn chosen(&self, cx: &App) -> Option<String> {
        self.names.get(self.rows.read(cx).chosen()?).cloned()
    }

    /// Chooses the bookmark that was typed, if there is one.
    fn name_typed(&mut self, cx: &mut Context<Self>) {
        let typed = self.name.read(cx).text().to_lowercase();
        let on = self.names.iter().position(|n| n.to_lowercase() == typed);
        self.rows.update(cx, |r, cx| r.put(on, cx));
        cx.notify();
    }

    fn take_name(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.chosen(cx) {
            self.name.update(cx, |f, cx| f.set(&name, cx));
        }
        cx.notify();
    }

    fn go(&mut self, cx: &mut Context<Self>) {
        self.go = self.chosen(cx);
        cx.emit(Confirmed);
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.chosen(cx) {
            self.desk.update(cx, |d, cx| d.edit(cx, |s| s.delete_bookmark(&name)));
            self.list(cx);
        }
    }
}

impl Render for BookmarkForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let name = framed(self.name.focus_handle(cx).is_focused(w)).w(px(270.0));
        let name = line("Name", name.child(div().flex_1().min_w_0().child(self.name.clone())));
        let orders = ORDERS.iter().enumerate().map(|(i, order)| {
            radio(order, self.by_place == (i == 1))
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.by_place = i == 1;
                    f.list(cx);
                }))
                .child(*order)
        });
        let orders = segments("bookmark-orders", Some(usize::from(self.by_place)), orders.collect(), w, cx);
        let orders = line("Sort by", orders.role(Role::RadioGroup).aria_label("Sort by"));
        let hidden =
            switch_line("Hidden bookmarks", "Those that programs make for tables and references.", Some(self.hidden));
        let hidden = hidden.on_click(cx.listener(|f, _, _, cx| {
            f.hidden = !f.hidden;
            f.list(cx);
        }));
        // They are there with the first bookmark, and wait for one to be chosen.
        let some = self.rows.read(cx).chosen().is_some();
        let buttons = (!self.names.is_empty()).then(|| {
            let go = button("Go To", false);
            let delete = button("Delete", false).text_color(t.danger);
            let go = if some { go.on_click(cx.listener(|f, _, _, cx| f.go(cx))) } else { go };
            let delete = if some { delete.on_click(cx.listener(|f, _, _, cx| f.delete(cx))) } else { delete };
            let both = [go, delete].map(|b| b.when(!some, |b| b.opacity(0.45)));
            div().flex().gap(px(8.0)).children(both)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(None, vec![name.into_any_element()]))
            .child(div().h(px(210.0)).child(self.rows.clone()))
            .children(buttons)
            .child(card(None, vec![orders.into_any_element(), hidden.into_any_element()]))
    }
}

impl Form for Entity<BookmarkForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (460.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Add"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        if let Some(name) = f.go.clone() {
            return Ok(Some(Deed::change(move |s| s.go_to_bookmark(&name).map(|_| ()))));
        }
        let name = f.name.read(cx).text().trim().to_string();
        Ok(Some(Deed::change(move |s| s.set_bookmark(&name))))
    }
}
