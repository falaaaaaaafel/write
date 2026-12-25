//! Asks which sources to cite at the caret, or changes the citation that is there.
use crate::{
    act::Act,
    amount::Confirmed,
    citations::{Shown, long_name, note_name, short_name, sign},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, card, icon, line, search_box, switch_line, text_box},
    rows::{Chose, Row, Rows},
    runs::{plain, sheet, words},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    Role, SharedString, Subscription, Toggled, Window, div, prelude::*,
};
use write_cite::{Cite, Run};
use write_doc::InText;

/// The places in a source, as people and as styles call them.
const PLACES: [(&str, &str); 22] = [
    ("Page", "page"),
    ("Chapter", "chapter"),
    ("Section", "section"),
    ("Paragraph", "paragraph"),
    ("Article", "article-locator"),
    ("Verse", "verse"),
    ("Volume", "volume"),
    ("Part", "part"),
    ("Book", "book"),
    ("Issue", "issue"),
    ("Figure", "figure"),
    ("Table", "table"),
    ("Equation", "equation"),
    ("Line", "line"),
    ("Column", "column"),
    ("Folio", "folio"),
    ("Note", "note"),
    ("Appendix", "appendix"),
    ("Entry", "sub-verbo"),
    ("Rule", "rule"),
    ("Scene", "scene"),
    ("Time", "timestamp"),
];

pub struct CiteForm {
    desk: Entity<Desk>,
    /// The citation that there is.
    had: Option<InText>,
    /// What it will cite, and which of them the boxes are about. One without a source waits for it.
    cites: Vec<Cite>,
    on: usize,
    sources: Shown,
    find: Entity<Field>,
    rows: Entity<Rows>,
    label: Entity<Combo>,
    /// The place in the source, what comes before the citation and what after it.
    boxes: [Entity<Field>; 3],
    /// What it will say.
    said: Vec<Run>,
    /// Where it goes, if that is not the text itself.
    place: Option<SharedString>,
    then: Option<Act>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for CiteForm {}

impl Focusable for CiteForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.focus_handle(cx)
    }
}

impl CiteForm {
    /// With `begun`, it goes on with what was chosen already.
    pub fn new(desk: Entity<Desk>, begun: Option<Vec<Cite>>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = desk.read(cx).session().clone();
        let s = session.borrow();
        let had = s.citation_here();
        let mut cites = begun.or_else(|| Some(had.as_ref()?.citation.cites.clone())).unwrap_or_default();
        if cites.is_empty() {
            cites.push(Cite::default());
        }
        let on = cites.iter().position(|c| c.id.is_empty()).unwrap_or(0);
        let inside = s.snapshot().note_with(s.selection().head.para).is_some();
        let place = if had.is_none() && !inside { note_name(&s.cite_style_or_usual()) } else { None };
        let sources = Shown::new(s.sources());
        drop(s);
        let find = cx.new(|cx| Field::new("Find a source", "Name, year or title", w, cx));
        let rows = cx.new(|cx| Rows::new("Sources", cx));
        let label = cx.new(|cx| {
            let names = PLACES.iter().map(|p| p.0.into()).collect();
            Combo::new("Kind of place", names, false, Leaving::Keeps, w, cx)
        });
        let boxes = [("Place in the source", "12–15"), ("Before", "see"), ("After", "for example")]
            .map(|(name, hint)| cx.new(|cx| Field::new(name, hint, w, cx)));
        let mut watch = vec![
            cx.subscribe(&find, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Step(down) => f.rows.update(cx, |r, cx| r.step(if *down { 1 } else { -1 }, cx)),
                Typed::Changed(_) => f.sift(cx),
                Typed::Left => cx.notify(),
            }),
            cx.subscribe(&rows, |f, rows, _: &Chose, cx| {
                let key = rows.read(cx).chosen().and_then(|i| f.sources.key(i)).map(str::to_string);
                f.take(key, cx);
            }),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&label, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.observe(&label, |f, _, cx| f.heed(cx)),
        ];
        watch.extend(boxes.iter().map(|b| {
            cx.subscribe(b, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Changed(_) => f.heed(cx),
                _ => cx.notify(),
            })
        }));
        let (said, then) = (vec![], None);
        let mut form =
            CiteForm { desk, had, cites, on, sources, find, rows, label, boxes, said, place, then, _watch: watch };
        form.sift(cx);
        form.turn(on, cx);
        form
    }

    /// Lists the sources in which the words are that were typed. The first of them is chosen, unless the one that
    /// was chosen before is among them.
    fn sift(&mut self, cx: &mut Context<Self>) {
        let text = self.find.read(cx).text().trim().to_string();
        self.sources.sift(&text);
        let was = self.sources.place(&self.cites[self.on].id);
        let on = was.or_else(|| (!text.is_empty() && !self.sources.seen.is_empty()).then_some(0));
        let t = theme();
        let row = |i: &usize| {
            let s = &self.sources.all[*i];
            Row { text: long_name(&s.data).into(), icon: Some(sign(t, &s.data)), ..Row::default() }
        };
        let rows = self.sources.seen.iter().map(row).collect();
        let none = match self.sources.all.is_empty() {
            true => "This document has no sources yet. Add them with the button above.".to_string(),
            false => format!("No source has “{text}” in it."),
        };
        self.rows.update(cx, |r, cx| r.fill(rows, on, none, cx));
        if was.is_none() && on.is_some() {
            let key = self.sources.key(0).map(str::to_string);
            self.take(key, cx);
        }
        cx.notify();
    }

    /// Cites this source.
    fn take(&mut self, key: Option<String>, cx: &mut Context<Self>) {
        self.cites[self.on].id = key.unwrap_or_default();
        self.look(cx);
    }

    /// Turns to another one of the cited sources, and shows what is said about it.
    fn turn(&mut self, on: usize, cx: &mut Context<Self>) {
        self.on = on;
        let c = self.cites[on].clone();
        let label = c.label.as_deref().unwrap_or("page");
        let label = PLACES.iter().find(|p| p.1 == label).map_or(label, |p| p.0).to_string();
        self.label.update(cx, |l, cx| l.put(label.into(), cx));
        let texts = [c.locator.unwrap_or_default(), c.prefix, c.suffix];
        for (field, text) in self.boxes.iter().zip(texts) {
            field.update(cx, |f, cx| f.set(&text, cx));
        }
        let place = self.sources.place(&self.cites[on].id);
        self.rows.update(cx, |r, cx| r.put(place, cx));
        self.look(cx);
    }

    /// Takes what is in the boxes.
    fn heed(&mut self, cx: &mut Context<Self>) {
        let [place, before, after] = [0, 1, 2].map(|i| self.boxes[i].read(cx).text().to_string());
        let label = self.label.read(cx).value(cx);
        let label = PLACES.iter().find(|p| *p.0 == *label).map_or(label.to_string(), |p| p.1.into());
        let c = &mut self.cites[self.on];
        let (some, was) = (!place.trim().is_empty(), c.clone());
        (c.locator, c.label) = (some.then_some(place), some.then_some(label));
        (c.prefix, c.suffix) = (before, after);
        if *c != was {
            self.look(cx);
        }
    }

    /// Those that have a source.
    fn chosen(&self) -> Vec<Cite> {
        self.cites.iter().filter(|c| !c.id.is_empty()).cloned().collect()
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let cites = self.chosen();
        let session = self.desk.read(cx).session().clone();
        self.said = if cites.is_empty() { vec![] } else { session.borrow_mut().preview_citation(&cites) };
        cx.notify();
    }

    fn add(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.cites.push(Cite::default());
        self.find.update(cx, |f, cx| f.set("", cx));
        self.sift(cx);
        self.turn(self.cites.len() - 1, cx);
        w.focus(&self.find.focus_handle(cx), cx);
    }

    fn remove(&mut self, i: usize, cx: &mut Context<Self>) {
        self.cites.remove(i);
        let on = if self.on > i { self.on - 1 } else { self.on.min(self.cites.len() - 1) };
        self.turn(on, cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// What the citation will say, on a piece of paper.
    fn preview(&self) -> AnyElement {
        let t = theme();
        let said = plain(&self.said);
        let paper = sheet(15.0).id("preview").role(Role::Note).debug_selector(|| "preview".into());
        let paper = paper.w_full().min_h(px(58.0)).px(px(16.0)).py(px(12.0)).rounded(px(16.0));
        let paper = paper.flex().flex_col().items_center().justify_center();
        let paper = match said.is_empty() {
            true => paper.aria_label("Nothing is chosen yet").child(div().text_color(t.quiet).child("…")),
            false => paper.aria_label(said).child(div().max_w_full().text_center().child(words(&self.said))),
        };
        let place = self.place.clone().map(|p| {
            div().pt(px(5.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.quiet).text_center().child(p)
        });
        div().child(paper).children(place).into_any_element()
    }

    /// The sources that it will cite, one next to the other.
    fn slots(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let several = self.cites.len() > 1;
        let slot = |(i, c): (usize, &Cite)| {
            let on = i == self.on;
            let known = self.sources.find(&c.id).map(|s| short_name(&s.data)).filter(|n| !n.is_empty());
            let name: SharedString = match (&known, c.id.is_empty()) {
                (Some(name), _) => name.clone().into(),
                (_, true) => "Choose a Source".into(),
                _ => "Without a Name".into(),
            };
            let gone = format!("Leave Out {name}");
            let out = several.then(|| {
                div()
                    .id(("out", i))
                    .role(Role::Button)
                    .aria_label(gone.clone())
                    .debug_selector(|| gone.clone())
                    .tab_index(0)
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .hover(|s| s.bg(t.hover))
                    .focus_visible(|s| s.border_color(t.accent))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .on_click(cx.listener(move |f, _, _, cx| {
                        cx.stop_propagation();
                        f.remove(i, cx);
                    }))
                    .child(icon("x", 11.0, t.quiet))
            });
            div()
                .flex()
                .items_center()
                .rounded_full()
                .bg(if on { t.chosen } else { t.fill })
                .when(several, |d| d.pr(px(3.0)))
                .child(
                    div()
                        .id(("slot", i))
                        .role(Role::RadioButton)
                        .aria_label(name.clone())
                        .aria_toggled(if on { Toggled::True } else { Toggled::False })
                        .debug_selector(|| format!("slot {name}"))
                        .tab_index(0)
                        .h(px(30.0))
                        .max_w(px(210.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .focus_visible(|s| s.border_color(t.accent))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                        .on_click(cx.listener(move |f, _, _, cx| f.turn(i, cx)))
                        .child(div().min_w_0().truncate().child(name)),
                )
                .children(out)
        };
        let slots: Vec<_> = self.cites.iter().enumerate().map(slot).collect();
        let more = (!self.cites.iter().any(|c| c.id.is_empty())).then(|| {
            button("Add Another Source", false)
                .h(px(30.0))
                .px(px(12.0))
                .gap(px(6.0))
                .on_click(cx.listener(|f, _, w, cx| f.add(w, cx)))
        });
        let group = div().id("slots").role(Role::RadioGroup).aria_label("Sources of This Citation");
        group.flex().flex_wrap().gap(px(6.0)).children(slots).children(more).into_any_element()
    }
}

impl Render for CiteForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let [place, before, after] = &self.boxes;
        let place = div()
            .flex()
            .gap(px(8.0))
            .child(div().w(px(150.0)).child(self.label.clone()))
            .child(text_box(place, w, cx).w(px(162.0)));
        let without = switch_line(
            "Leave out the author",
            "For when the sentence names them already.",
            Some(self.cites[self.on].suppress_author),
        );
        let without = without.on_click(cx.listener(|f, _, _, cx| {
            let c = &mut f.cites[f.on];
            c.suppress_author = !c.suppress_author;
            f.look(cx);
        }));
        let sources = button("Sources…", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| {
            f.then = Some(Act::Sources(None, Some(f.cites.clone())));
            cx.emit(Confirmed);
        }));
        let own = self.had.as_ref().filter(|c| c.own).map(|_| {
            let says =
                "Somebody wrote the text of this citation by hand. Change writes it as the style wants it again.";
            div()
                .id("own")
                .role(Role::Note)
                .aria_label(says)
                .px(px(14.0))
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(t.quiet)
                .child(says)
        });
        let lines = vec![
            line("Place in the source", place).into_any_element(),
            line("Before", text_box(before, w, cx).w(px(320.0))).into_any_element(),
            line("After", text_box(after, w, cx).w(px(320.0))).into_any_element(),
            without.into_any_element(),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.preview())
            .children(own)
            .child(self.slots(cx))
            .child(div().flex().gap(px(8.0)).child(search_box(&self.find, w, cx).flex_1()).child(sources))
            .child(div().h(px(174.0)).child(self.rows.clone()))
            .child(card(None, lines))
    }
}

impl Form for Entity<CiteForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, None)
    }
    fn verb(&self, cx: &App) -> &'static str {
        if self.read(cx).had.is_some() { "Change" } else { "Insert" }
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        if let Some(act) = f.then.clone() {
            return Ok(Some(Deed::Then(act)));
        }
        let cites = f.chosen();
        if cites.is_empty() {
            return Err("Choose the source to cite.".into());
        }
        Ok(match f.had.clone() {
            None => Some(Deed::change(move |s| s.cite(&cites))),
            Some(c) if c.citation.cites == cites && !c.own => None,
            Some(c) => Some(Deed::change(move |s| s.change_citation(&c, &cites))),
        })
    }
}
