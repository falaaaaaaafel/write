//! The panel for finding text and replacing it. It lies over the pages, and the text can be worked
//! on while it is there.
use crate::{
    act::Act,
    desk::Desk,
    field::{Field, Typed},
    kit::{framed, icon, press, strong, switch, tiny},
    size::px,
    theme::{floating, theme},
};
use gpui::{
    Context, Div, Entity, Focusable, IntoElement, MouseButton, Render, Role, SharedString, Subscription, Window, div,
    prelude::*,
};
use write_doc::Selection;
use write_session::{Query, Replaced};

pub struct Finder {
    desk: Entity<Desk>,
    find: Entity<Field>,
    with: Entity<Field>,
    query: Query,
    shown: bool,
    /// Whether the panel also offers to replace.
    replacing: bool,
    /// Where looking begins while the text to find is being typed.
    from: Option<Selection>,
    /// What came of replacing.
    said: Option<SharedString>,
    _watch: [Subscription; 3],
}

impl Finder {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| Field::new("Find", "Find in the document", w, cx));
        let with = cx.new(|cx| Field::new("Replace with", "Replace with", w, cx));
        let watch = [
            cx.observe(&desk, |_, _, cx| cx.notify()),
            cx.subscribe_in(&find, w, |f, _, e: &Typed, _, cx| match e {
                Typed::Changed(_) => f.look(cx),
                Typed::Enter(back) => f.next(*back, cx),
                Typed::Step(_) | Typed::Left => {}
            }),
            cx.subscribe_in(&with, w, |f, _, e: &Typed, _, cx| {
                if let Typed::Enter(_) = e {
                    f.replace(cx);
                }
            }),
        ];
        Finder {
            desk,
            find,
            with,
            query: Query::default(),
            shown: false,
            replacing: false,
            from: None,
            said: None,
            _watch: watch,
        }
    }

    /// Shows the panel, with the selected words to look for.
    pub fn open(&mut self, replacing: bool, w: &mut Window, cx: &mut Context<Self>) {
        let (chosen, selection) = {
            let s = self.desk.read(cx).session().borrow();
            let text = s.copy().filter(|_| s.any_selected()).map(|c| c.text().to_string());
            (text.filter(|t| t.chars().count() < 200 && !t.contains(['\n', '\t'])), s.selection())
        };
        (self.shown, self.said) = (true, None);
        self.replacing = replacing;
        self.from = Some(selection);
        self.find.update(cx, |f, cx| {
            if let Some(text) = &chosen {
                f.set(text, cx);
            }
            f.select_all(cx);
        });
        let text = self.find.read(cx).text().to_string();
        self.query.text = text;
        // With something to look for in place, the next thing to write is what replaces it.
        let first = if replacing && chosen.is_some() { &self.with } else { &self.find };
        w.focus(&first.focus_handle(cx), cx);
        self.mark(cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.shown = false;
        self.mark(cx);
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Lets the pages show every place that was found.
    fn mark(&mut self, cx: &mut Context<Self>) {
        let query = Some(self.query.clone()).filter(|q| self.shown && !q.text.is_empty());
        // Nothing that is looked for may end up behind the panel.
        let cover = if !self.shown { 0.0 } else { self.height() + 24.0 };
        self.desk.update(cx, |d, cx| d.mark(query, cover, cx));
        cx.notify();
    }

    fn height(&self) -> f32 {
        if self.replacing { 128.0 } else { 88.0 }
    }

    /// Goes to the first place from where looking began.
    fn look(&mut self, cx: &mut Context<Self>) {
        self.query.text = self.find.read(cx).text().to_string();
        self.said = None;
        self.mark(cx);
        let (query, from) = (self.query.clone(), self.from);
        self.desk.update(cx, |d, cx| {
            d.go_far(cx, |s| {
                if let Some(from) = from.filter(|f| s.snapshot().para(f.head.para).is_some()) {
                    let (start, _) = s.snapshot().ordered(from).unwrap_or((from.head, from.head));
                    s.select(start, start);
                }
                s.find_next(&query, false);
            });
        });
    }

    pub fn next(&mut self, back: bool, cx: &mut Context<Self>) {
        self.said = None;
        let query = self.query.clone();
        self.desk.update(cx, |d, cx| d.go_far(cx, |s| s.find_next(&query, back)));
        self.from = Some(self.desk.read(cx).session().borrow().selection());
        cx.notify();
    }

    pub fn replace(&mut self, cx: &mut Context<Self>) {
        self.said = None;
        let (query, with) = (self.query.clone(), self.with.read(cx).text().to_string());
        self.desk.update(cx, |d, cx| d.edit(cx, |s| s.replace(&query, &with)));
    }

    pub fn replace_all(&mut self, cx: &mut Context<Self>) {
        let (query, with) = (self.query.clone(), self.with.read(cx).text().to_string());
        let n = self.desk.update(cx, |d, cx| d.edit(cx, |s| s.replace_all(&query, &with)));
        self.said = n.map(|n| match n {
            Replaced { done, all } if done < all => format!("{done} of {all} replaced").into(),
            Replaced { done, .. } => format!("{done} replaced").into(),
        });
        cx.notify();
    }

    /// How many places there are, and which one is selected.
    fn count(&self, cx: &Context<Self>) -> (SharedString, bool) {
        if let Some(said) = &self.said {
            return (said.clone(), true);
        }
        if self.query.text.is_empty() {
            return ("".into(), true);
        }
        let s = self.desk.read(cx).session().borrow();
        let hits = s.find(&self.query);
        match (hits.len(), s.found_here(&hits)) {
            (0, _) => ("Not found".into(), false),
            (n, Some(i)) => (format!("{} of {n}", i + 1).into(), true),
            (n, None) => (format!("{n} found").into(), true),
        }
    }
}

impl Render for Finder {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let (count, good) = self.count(cx);
        let some = !self.query.text.is_empty() && good;
        let row = || div().flex().items_center().gap(px(6.0));
        let [first, second] = [&self.find, &self.with].map(|f| f.focus_handle(cx).is_focused(w));
        let button = |name: &'static str, act| {
            press(name, name, act, some)
                .h(px(30.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .rounded_full()
                .bg(t.fill)
                .when(some, |d| d.hover(|s| s.bg(t.press)))
                .child(strong(div()).child(name))
        };
        let look = row()
            .child(
                framed(first)
                    .flex_1()
                    .gap(px(8.0))
                    .child(icon("magnifying-glass", 14.0, t.quiet))
                    .child(self.find.clone())
                    .child(
                        div()
                            .id("count")
                            .role(Role::Status)
                            .aria_label(count.clone())
                            .flex_none()
                            .text_size(px(12.0))
                            .text_color(if good { t.faint } else { t.danger })
                            .child(count),
                    ),
            )
            .child(tiny("caret-up", "Previous", Act::FindNext(true), some))
            .child(tiny("caret-down", "Next", Act::FindNext(false), some))
            .child(tiny("x", "Close Find", Act::CloseFind, true));
        let flag = |name: &'static str, on: bool, flip: fn(&mut Query), cx: &mut Context<Self>| {
            switch(name, Some(on)).on_click(cx.listener(move |f, _, _, cx| {
                flip(&mut f.query);
                f.look(cx);
            }))
        };
        let flags: Div = row()
            .gap(px(18.0))
            .child(flag("Match case", self.query.case, |q| q.case = !q.case, cx))
            .child(flag("Whole words", self.query.whole, |q| q.whole = !q.whole, cx));
        div()
            .id("finder")
            .role(Role::Search)
            .aria_label("Find and Replace")
            .occlude()
            .w(px(420.0))
            .p(px(12.0))
            .rounded(px(24.0))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .child(look)
            .when(self.replacing, |d| {
                d.child(
                    row()
                        .child(
                            framed(second)
                                .flex_1()
                                .gap(px(8.0))
                                .child(icon("swap", 14.0, t.quiet))
                                .child(self.with.clone()),
                        )
                        .child(button("Replace", Act::ReplaceNext))
                        .child(button("Replace All", Act::ReplaceAll)),
                )
            })
            .child(flags)
    }
}
