//! Asks for something in the document that a reference is to lead to, and what the reference says about it.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, framed, icon, line, switch_line},
    labels::labels,
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{NoteKind, Reference, Show, Target, TargetKind, Way};

pub struct ReferenceForm {
    desk: Entity<Desk>,
    kind: Entity<Combo>,
    kinds: Vec<(SharedString, TargetKind)>,
    show: Entity<Combo>,
    how: Reference,
    between: Entity<Field>,
    /// A part of the text of what the list shows.
    find: Entity<Field>,
    rows: Entity<Rows>,
    targets: Vec<Target>,
    /// Which of them the list shows.
    seen: Vec<usize>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for ReferenceForm {}

impl Focusable for ReferenceForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.focus_handle(cx)
    }
}

/// What is said about something of a kind, in words.
fn show_name(kind: &TargetKind, show: Show) -> &'static str {
    match (show, kind) {
        (Show::Text, TargetKind::Caption(_)) => "Whole caption",
        (Show::Text, TargetKind::Heading) => "Heading text",
        (Show::Text, TargetKind::Bookmark) => "Bookmarked text",
        (Show::Text, TargetKind::Numbered) => "Paragraph text",
        (Show::Text, TargetKind::Note(_)) => "Text",
        (Show::LabelAndNumber, _) => "Label and number",
        (Show::CaptionText, _) => "Caption text",
        (Show::Page, _) => "Page number",
        (Show::Number(Way::Near), _) => "Number",
        (Show::Number(Way::Own), _) => "Number (no context)",
        (Show::Number(Way::Whole), _) => "Number (full context)",
        (Show::Mark { raised: false }, _) => "Note number",
        (Show::Mark { raised: true }, _) => "Note number, raised",
        (Show::Beside, _) => "Above or below",
    }
}

fn picture(kind: &TargetKind) -> (&'static str, gpui::Hsla) {
    let t = theme();
    match kind {
        TargetKind::Numbered => ("list-numbers", t.blue),
        TargetKind::Heading => ("text-h", t.green),
        TargetKind::Bookmark => ("bookmark-simple", t.violet),
        TargetKind::Caption(_) => ("subtitles", t.amber),
        TargetKind::Note(_) => ("text-superscript", t.rose),
    }
}

impl ReferenceForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut kinds: Vec<(SharedString, TargetKind)> = vec![
            ("Heading".into(), TargetKind::Heading),
            ("Numbered item".into(), TargetKind::Numbered),
            ("Bookmark".into(), TargetKind::Bookmark),
            ("Footnote".into(), TargetKind::Note(NoteKind::Foot)),
            ("Endnote".into(), TargetKind::Note(NoteKind::End)),
        ];
        kinds.extend(
            labels(&desk.read(cx).session().borrow(), cx)
                .into_iter()
                .map(|l| (l.clone().into(), TargetKind::Caption(l))),
        );
        let names: Vec<_> = kinds.iter().map(|k| k.0.clone()).collect();
        // One often makes several of the same kind.
        let last = desk.read(cx).session().borrow().last_reference().cloned();
        let on = last.as_ref().and_then(|(kind, _)| kinds.iter().position(|k| k.1 == *kind));
        let first = names[on.unwrap_or(0)].clone();
        let how = last.map(|l| l.1).unwrap_or_default();
        let kind = cx.new(|cx| {
            let mut c = Combo::new("Refer to", names, false, Leaving::Keeps, w, cx);
            c.put(first, cx);
            c
        });
        let show = cx.new(|cx| Combo::new("Show", vec![], false, Leaving::Keeps, w, cx));
        let between = cx.new(|cx| Field::new("Sign between numbers", "", w, cx));
        between.update(cx, |f, cx| f.set(&how.between, cx));
        let find = cx.new(|cx| Field::new("Find a place", "Find a place", w, cx));
        let rows = cx.new(|cx| Rows::new("Places", cx));
        let mut watch = Vec::new();
        for c in [&kind, &show] {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.extend([
            cx.subscribe(&kind, |f, _, _: &Picked, cx| f.turn(cx)),
            cx.subscribe(&show, |f, _, _: &Picked, cx| f.pick(cx)),
            cx.subscribe(&between, |_, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => cx.notify(),
            }),
            cx.subscribe(&find, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Step(down) => f.rows.update(cx, |r, cx| r.step(if *down { 1 } else { -1 }, cx)),
                Typed::Changed(_) => f.sift(cx),
                Typed::Left => cx.notify(),
            }),
            cx.subscribe(&rows, |_, _, _: &Chose, cx| cx.notify()),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ]);
        let (targets, seen) = (vec![], vec![]);
        let mut form =
            ReferenceForm { desk, kind, kinds, show, how, between, find, rows, targets, seen, _watch: watch };
        form.turn(cx);
        form
    }

    /// The kind that is chosen.
    fn now(&self, cx: &App) -> &TargetKind {
        let name = self.kind.read(cx).value(cx);
        self.kinds.iter().find(|k| k.0 == name).map_or(&self.kinds[0].1, |k| &k.1)
    }

    /// Shows what there is of another kind, and what can be said about that.
    fn turn(&mut self, cx: &mut Context<Self>) {
        let kind = self.now(cx).clone();
        self.targets = self.desk.read(cx).session().borrow().targets(&kind);
        if !kind.shows().contains(&self.how.show) {
            self.how.show = kind.shows()[0];
        }
        let shows: Vec<SharedString> = kind.shows().iter().map(|s| show_name(&kind, *s).into()).collect();
        let now = show_name(&kind, self.how.show);
        self.show.update(cx, |c, cx| {
            c.offer(shows.into(), None);
            c.put(now.into(), cx);
        });
        self.seen.clear();
        self.sift(cx);
    }

    /// Lists what has the text in it that is looked for.
    fn sift(&mut self, cx: &mut Context<Self>) {
        let (kind, was) = (self.now(cx).clone(), self.chosen(cx));
        let text = self.find.read(cx).text().trim().to_string();
        let part = text.to_lowercase();
        let fits = |i: &usize| self.targets[*i].text.to_lowercase().contains(&part);
        self.seen = (0..self.targets.len()).filter(fits).collect();
        let (image, tone) = picture(&kind);
        let row = |i: &usize| {
            let Target { text, level, .. } = &self.targets[*i];
            Row { text: text.clone().into(), level: *level, icon: Some((image, tone)), ..Row::default() }
        };
        let rows: Vec<Row> = self.seen.iter().map(row).collect();
        let none: SharedString = match &kind {
            _ if !self.targets.is_empty() => format!("Nothing here has “{text}” in it.").into(),
            TargetKind::Heading => {
                "There are no headings yet. Headings are made with the styles on the Home tab.".into()
            }
            TargetKind::Numbered => "There are no paragraphs with numbers yet.".into(),
            TargetKind::Bookmark => {
                "There are no bookmarks yet. Insert, Bookmark gives a name to what is selected.".into()
            }
            TargetKind::Note(NoteKind::Foot) => "There are no footnotes yet.".into(),
            TargetKind::Note(NoteKind::End) => "There are no endnotes yet.".into(),
            TargetKind::Caption(l) => format!("There are no captions with the label {l} yet.").into(),
        };
        // What was chosen stays so while it is there.
        let on = was.and_then(|w| self.seen.iter().position(|i| *i == w)).unwrap_or(0);
        let on = (!rows.is_empty()).then_some(on);
        self.rows.update(cx, |r, cx| r.fill(rows, on, none, cx));
        cx.notify();
    }

    /// The place that is chosen.
    fn chosen(&self, cx: &App) -> Option<usize> {
        self.rows.read(cx).chosen().and_then(|i| self.seen.get(i)).copied()
    }

    /// Shows something else about it.
    fn pick(&mut self, cx: &mut Context<Self>) {
        let (kind, name) = (self.now(cx).clone(), self.show.read(cx).value(cx));
        if let Some(show) = kind.shows().iter().find(|s| show_name(&kind, **s) == &*name) {
            self.how.show = *show;
        }
        cx.notify();
    }
}

impl Render for ReferenceForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choice = |name, c: &Entity<Combo>| line(name, div().w(px(270.0)).child(c.clone())).into_any_element();
        let mut lines = vec![choice("Refer to", &self.kind), choice("Show", &self.show)];
        let whole = self.how.show == Show::Number(Way::Whole);
        if whole {
            let field = framed(self.between.focus_handle(cx).is_focused(w)).w(px(72.0));
            let field = field.child(div().flex_1().min_w_0().child(self.between.clone()));
            lines.push(line("Sign between numbers", field).into_any_element());
        }
        let link = switch_line("Leads there", "Ctrl+click goes to the place.", Some(self.how.link));
        let link = link.on_click(cx.listener(|f, _, _, cx| {
            f.how.link = !f.how.link;
            cx.notify();
        }));
        let mut more = vec![link.into_any_element()];
        if matches!(self.how.show, Show::Page | Show::Number(_)) {
            let beside = switch_line("Add “above” or “below”", "As in 2.1 above.", Some(self.how.beside));
            let beside = beside.on_click(cx.listener(|f, _, _, cx| {
                f.how.beside = !f.how.beside;
                cx.notify();
            }));
            more.push(beside.into_any_element());
        }
        let find = framed(self.find.focus_handle(cx).is_focused(w)).w_full().gap(px(8.0));
        let find = find.child(icon("magnifying-glass", 14.0, theme().quiet));
        let find = find.child(div().flex_1().min_w_0().child(self.find.clone()));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(None, lines))
            .child(find)
            .child(div().h(px(230.0)).child(self.rows.clone()))
            .child(card(None, more))
    }
}

impl Form for Entity<ReferenceForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (500.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Insert"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let to = f.chosen(cx).map(|i| f.targets[i].clone());
        let to = to.ok_or("Choose the place that the reference is about.")?;
        let mut how = f.how.clone();
        how.beside &= matches!(how.show, Show::Page | Show::Number(_));
        how.between = match how.show {
            Show::Number(Way::Whole) => f.between.read(cx).text().into(),
            _ => String::new(),
        };
        Ok(Some(Deed::change(move |s| s.insert_reference(&to, &how))))
    }
}
