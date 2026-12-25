//! Asks where some words lead: to a page on the web or someone's address, or to a place in the document.
use crate::{
    act::Act,
    amount::Confirmed,
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, card, framed, line, radio, segments},
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{LinkGoal, LinkHere, Pos, TOP, TargetKind, field::LinkTo};

const KINDS: [&str; 2] = ["Web or E-mail", "This Document"];

pub struct LinkForm {
    /// The words of the link, when these can be typed.
    text: Option<Entity<Field>>,
    address: Entity<Field>,
    /// Whether it leads to a place in the document.
    inside: bool,
    places: Vec<LinkGoal>,
    rows: Entity<Rows>,
    /// The link that there is.
    had: Option<LinkHere>,
    remove: bool,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for LinkForm {}

impl Focusable for LinkForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.inside { self.rows.focus_handle(cx) } else { self.address.focus_handle(cx) }
    }
}

impl LinkForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let t = theme();
        let session = desk.read(cx).session().clone();
        let s = session.borrow();
        let (had, words) = (s.link_here(), s.link_text());
        // Where the link that there is leads in the document.
        let name = had.as_ref().and_then(|h| match &h.to {
            LinkTo::Bookmark(name) => Some(name.to_lowercase()),
            LinkTo::Address(_) => None,
        });
        let marks = s.bookmarks();
        let mark = marks.iter().find(|b| Some(b.name.to_lowercase()) == name);
        let goal: Option<Pos> = mark.map(|b| b.range.start);
        let shown = mark.filter(|b| !b.name.starts_with('_')).map(|b| b.name.clone());
        let mut on = (name.as_deref() == Some(TOP)).then_some(0);
        let mut places = vec![LinkGoal::Top];
        let icon = |image: &'static str, tone| Some((image, tone));
        let top = Row { text: "Top of the Document".into(), icon: icon("arrow-line-up", t.blue), ..Row::default() };
        let mut rows = vec![top];
        for (kind, image) in [(TargetKind::Heading, "text-h"), (TargetKind::Bookmark, "bookmark-simple")] {
            for to in s.targets(&kind) {
                let same = match (&shown, &kind) {
                    (Some(name), _) => kind == TargetKind::Bookmark && to.text == *name,
                    (None, kind) => *kind == TargetKind::Heading && goal.is_some_and(|g| g.para == to.at().para),
                };
                if same && on.is_none() {
                    on = Some(places.len());
                }
                rows.push(Row {
                    text: to.text.clone().into(),
                    level: to.level,
                    icon: icon(image, if kind == TargetKind::Heading { t.green } else { t.violet }),
                    ..Row::default()
                });
                places.push(LinkGoal::Place(to));
            }
        }
        drop(s);
        let mut watch = Vec::new();
        let mut field = |name: &'static str, hint: &'static str, text: &str, cx: &mut Context<Self>| {
            let field = cx.new(|cx| Field::new(name, hint, w, cx));
            field.update(cx, |f, cx| f.set(text, cx));
            watch.push(cx.subscribe(&field, |_, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => cx.notify(),
            }));
            field
        };
        let text = words.map(|t| field("Text", "The same as the address", &t, cx));
        let was = had.as_ref().and_then(|h| match &h.to {
            LinkTo::Address(a) => Some(a.strip_prefix("mailto:").unwrap_or(a)),
            LinkTo::Bookmark(_) => None,
        });
        let address = field("Address", "example.org or name@example.org", was.unwrap_or_default(), cx);
        let list = cx.new(|cx| Rows::new("Places", cx));
        list.update(cx, |r, cx| r.fill(rows, on, "", cx));
        watch.push(cx.subscribe(&list, |_, _, _: &Chose, cx| cx.notify()));
        watch.push(cx.subscribe(&list, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        LinkForm { text, address, inside: name.is_some(), places, rows: list, had, remove: false, _watch: watch }
    }
}

impl Render for LinkForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let boxed = |f: &Entity<Field>, w: &Window, cx: &App| {
            framed(f.focus_handle(cx).is_focused(w)).w(px(330.0)).child(div().flex_1().min_w_0().child(f.clone()))
        };
        let kinds = KINDS.iter().enumerate().map(|(i, name)| {
            radio(name, self.inside == (i == 1))
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, w, cx| {
                    f.inside = i == 1;
                    f.focus_handle(cx).focus(w, cx);
                    cx.notify();
                }))
                .child(*name)
        });
        let kinds = segments("link-kinds", Some(usize::from(self.inside)), kinds.collect(), w, cx);
        let kinds = kinds.role(Role::RadioGroup).aria_label("Link to");
        let text = match &self.text {
            Some(f) => line("Text", boxed(f, w, cx)),
            None => line("Text", div().pr(px(8.0)).text_color(t.quiet).child("What is selected")),
        };
        let mut lines = vec![text.into_any_element(), line("Link to", kinds).into_any_element()];
        if !self.inside {
            lines.push(line("Address", boxed(&self.address, w, cx)).into_any_element());
        }
        let remove = self.had.is_some().then(|| {
            div().flex().child(button("Remove Link", false).text_color(t.danger).on_click(cx.listener(
                |f, _, _, cx| {
                    f.remove = true;
                    cx.emit(Confirmed);
                },
            )))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(None, lines))
            .when(self.inside, |d| d.child(div().h(px(250.0)).child(self.rows.clone())))
            .children(remove)
    }
}

impl Form for Entity<LinkForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (500.0, None)
    }
    fn verb(&self, cx: &App) -> &'static str {
        if self.read(cx).had.is_some() { "Change" } else { "Insert" }
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        if f.remove {
            return Ok(Some(Deed::Then(Act::RemoveLink)));
        }
        let to = match f.inside {
            false => LinkGoal::Address(f.address.read(cx).text().into()),
            true => {
                let on = f.rows.read(cx).chosen().and_then(|i| f.places.get(i));
                on.ok_or("Choose the place in the document that the link leads to.")?.clone()
            }
        };
        let text = f.text.as_ref().map(|t| t.read(cx).text().to_string());
        Ok(Some(Deed::change(move |s| s.set_link(&to, text.as_deref()))))
    }
}
