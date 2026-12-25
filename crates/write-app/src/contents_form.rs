//! Tables of contents and lists of figures made to measure: what goes into them, and how their lines look.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    home::style_name,
    kit::{card, line, pair, radio, segments, switch_line},
    labels::labels,
    references::table_face,
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Stateful, Subscription, Window, div, prelude::*,
};
use write_doc::{Contents, format::StyleKind};
use write_session::{Listed, Session};

const LEADERS: [(&str, Option<char>); 5] =
    [("Nothing", None), ("Dots", Some('.')), ("Dashes", Some('-')), ("Line", Some('_')), ("Middle Dots", Some('·'))];
/// The levels that a style can have in a table.
const LEVELS: [&str; 10] = ["None", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
/// How many lines are shown beforehand.
const SHOWN: usize = 8;
const TITLE: &str = "Contents";

pub struct ContentsForm {
    desk: Entity<Desk>,
    /// Whether it is about the table at the caret and not about a new one.
    change: bool,
    now: Contents,
    titled: bool,
    tab: usize,
    levels: Entity<Amount>,
    label: Entity<Combo>,
    /// The styles besides those of headings, by name.
    styles: Vec<String>,
    rows: Entity<Rows>,
    /// How it will begin.
    first: Vec<Listed>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for ContentsForm {}

impl Focusable for ContentsForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.now.plan.of_figures { self.label.focus_handle(cx) } else { self.levels.focus_handle(cx) }
    }
}

/// The styles for paragraphs that are not there for headings or for the table itself.
fn others(s: &Session) -> Vec<String> {
    let own = |name: &str| {
        let name = name.to_lowercase();
        ["heading ", "toc ", "table of figures"].iter().any(|k| name.starts_with(k))
    };
    let all = s.styles();
    let paras = all.iter().filter(|c| c.draft.kind == StyleKind::Paragraph && !own(&c.draft.name));
    paras.map(|c| c.draft.name.clone()).collect()
}

impl ContentsForm {
    /// For another table of the headings, or of the captions, or for the one at the caret.
    pub fn new(desk: Entity<Desk>, figures: bool, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (here, styles, labels) = {
            let s = desk.read(cx).session().borrow();
            (s.contents(), others(&s), labels(&s, cx))
        };
        let change = here.is_some();
        let now = here.unwrap_or_else(|| match figures {
            true => Contents::figures(&labels[0]),
            false => Contents::headings(3),
        });
        let down_to = now.plan.headings.as_ref().map_or(3, |h| *h.end());
        let count = |cx: &mut Context<Amount>, w: &mut Window| {
            Amount::new("Levels", Measure::Count, (1.0, 9.0), Some(down_to as f32), w, cx)
        };
        let levels = cx.new(|cx| count(cx, w));
        let own = now.plan.captions.clone().unwrap_or_default();
        // A field has one word for a label of several.
        let own = labels.iter().find(|l| l.replace(' ', "_") == own.replace(' ', "_")).cloned().unwrap_or(own);
        let options = labels.into_iter().map(SharedString::from).collect();
        let label = cx.new(|cx| {
            let mut c = Combo::new("Captions with the label", options, false, Leaving::Keeps, w, cx);
            c.put(own.into(), cx);
            c
        });
        let rows = cx.new(|cx| Rows::new("Styles", cx));
        let watch = vec![
            cx.observe(&levels, |f, _, cx| f.look(cx)),
            cx.subscribe(&levels, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&label, |f, _, _: &Picked, cx| f.look(cx)),
            cx.subscribe(&label, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&rows, |_, _, _: &Chose, cx| cx.notify()),
        ];
        let titled = !change && !now.plan.of_figures;
        let first = vec![];
        let mut form =
            ContentsForm { desk, change, now, titled, tab: 0, levels, label, styles, rows, first, _watch: watch };
        form.list_styles(Some(0), cx);
        form.look(cx);
        form
    }

    /// The table that the form asks for now.
    fn asked(&self, cx: &App) -> Contents {
        let mut c = self.now.clone();
        if let (Some(h), Some(n)) = (&mut c.plan.headings, self.levels.read(cx).value(cx)) {
            *h = (*h.start()).min(n as usize)..=n as usize;
        }
        let label = self.label.read(cx).value(cx);
        if c.plan.of_figures && !label.trim().is_empty() {
            c.plan.captions = Contents::figures(&label).plan.captions;
        }
        c
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let c = self.asked(cx);
        self.first = self.desk.read(cx).session().borrow().listed(&c, SHOWN);
        cx.notify();
    }

    fn turn(&mut self, change: impl FnOnce(&mut Contents), cx: &mut Context<Self>) {
        change(&mut self.now);
        self.look(cx);
    }

    /// The level that a style has in the table.
    fn level_of(&self, style: &str) -> Option<usize> {
        self.now.plan.styles.iter().find(|s| s.0.eq_ignore_ascii_case(style)).map(|s| s.1)
    }

    fn list_styles(&mut self, on: Option<usize>, cx: &mut Context<Self>) {
        let row = |name: &String| {
            let more = self.level_of(name).map_or("".into(), |l| format!("Level {l}").into());
            Row { text: style_name(name), more, ..Row::default() }
        };
        let all = self.styles.iter().map(row).collect();
        self.rows.update(cx, |r, cx| r.fill(all, on, "There are no other styles.", cx));
    }

    /// Gives the chosen style a level, or takes it out of the table.
    fn set_level(&mut self, level: Option<usize>, cx: &mut Context<Self>) {
        let on = self.rows.read(cx).chosen();
        let Some(name) = on.and_then(|i| self.styles.get(i)).cloned() else { return };
        let all = &mut self.now.plan.styles;
        all.retain(|s| !s.0.eq_ignore_ascii_case(&name));
        all.extend(level.map(|l| (name, l)));
        self.list_styles(on, cx);
        self.look(cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn sheet(&self, cx: &App) -> AnyElement {
        let name = "Preview of the table";
        let c = self.asked(cx);
        let face = table_face(&self.first, &c, self.titled.then_some(TITLE), 11.0);
        let told: Vec<_> =
            self.first.iter().map(|l| format!("{} {}", l.text, l.page.as_deref().unwrap_or(""))).collect();
        let sheet = div().id(name).role(Role::Group).aria_label(name).debug_selector(|| name.to_string());
        let lines = div().id("lines").role(Role::Note).aria_label(told.join("; "));
        sheet
            .h(px(190.0))
            .flex_none()
            .overflow_hidden()
            .rounded(px(16.0))
            .bg(theme().fill)
            .p(px(12.0))
            .child(lines.size_full().child(face))
            .into_any_element()
    }

    fn switch(
        &self,
        name: &'static str,
        meaning: &'static str,
        on: impl Into<Option<bool>>,
        change: fn(&mut Contents, bool),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = on.into();
        let turn = move |f: &mut Self, cx: &mut Context<Self>| f.turn(|c| change(c, on != Some(true)), cx);
        switch_line(name, meaning, on).on_click(cx.listener(move |f, _, _, cx| turn(f, cx)))
    }

    fn lines(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let plan = &self.now.plan;
        let down_to = self.levels.read(cx).value(cx).map_or(9, |l| l as usize);
        // Some tables have pages for a part of their levels only.
        let on = match &plan.pageless {
            None => Some(true),
            Some(l) if *l.start() == 1 && *l.end() >= down_to => Some(false),
            Some(_) => None,
        };
        let pages = on != Some(false);
        let aligned = plan.between.is_none();
        let at = LEADERS.iter().position(|l| l.1 == self.now.leader);
        // Those that Write makes. The last is there for a table that has it already.
        let count = if at == Some(4) { 5 } else { 4 };
        let leaders = LEADERS[..count].iter().map(|(name, sign)| {
            radio(name, self.now.leader == *sign)
                .h(px(26.0))
                .px(px(11.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(|c| c.leader = *sign, cx)))
                .child(*name)
        });
        let leaders = segments("leaders", at, leaders.collect(), w, cx).role(Role::RadioGroup);
        let leaders = leaders.aria_label("Fill the space before pages with");
        let show = self.switch("Show page numbers", "", on, |c, on| c.plan.pageless = (!on).then_some(1..=9), cx);
        let right = self.switch(
            "Page numbers at the right",
            "",
            aligned,
            |c, on| c.plan.between = (!on).then(|| " ".to_string()),
            cx,
        );
        let links = self.switch(
            "Lines are links",
            "Ctrl+click on a line goes to its place in the text.",
            plan.links,
            |c, on| c.plan.links = on,
            cx,
        );
        let mut what = Vec::new();
        if plan.of_figures {
            what.push(line("Captions with the label", div().w(px(190.0)).child(self.label.clone())).into_any_element());
            let whole = |c: &mut Contents, on: bool| c.plan.bare = !on;
            what.push(
                self.switch("Label and number in front of the text", "", !plan.bare, whole, cx).into_any_element(),
            );
        } else {
            let levels = div().w(px(92.0)).child(self.levels.clone());
            let titled = switch_line("Title above the table", "", Some(self.titled));
            let titled = titled.on_click(cx.listener(|f, _, _, cx| {
                f.titled = !f.titled;
                cx.notify();
            }));
            let levels = line("Levels", levels);
            what.push(match self.change {
                true => levels.into_any_element(),
                false => pair(levels, titled).into_any_element(),
            });
        }
        let mut how = vec![match pages {
            true => pair(show, right).into_any_element(),
            false => show.into_any_element(),
        }];
        if pages && aligned {
            how.push(line("Fill the space with", leaders).into_any_element());
        }
        how.push(links.into_any_element());
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.sheet(cx))
            .child(card(None, what))
            .child(card(None, how))
            .into_any_element()
    }

    fn sources(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let plan = &self.now.plan;
        let headings = self.switch(
            "Heading styles",
            "Heading 1 and those below it, down to the last level.",
            plan.headings.is_some(),
            |c, on| c.plan.headings = on.then_some(1..=3),
            cx,
        );
        let outline = self.switch(
            "Paragraphs with an outline level",
            "Text that was given a level by itself, without a heading style.",
            plan.outline,
            |c, on| c.plan.outline = on,
            cx,
        );
        let entries = self.switch(
            "Entries marked in the text",
            "Hidden TC fields, which some documents have.",
            plan.entries.is_some(),
            |c, on| c.plan.entries = on.then(|| ("C".into(), 1..=9)),
            cx,
        );
        let chosen = self.rows.read(cx).chosen().and_then(|i| self.styles.get(i));
        let now = chosen.map(|n| self.level_of(n).unwrap_or(0));
        let levels = LEVELS.iter().enumerate().map(|(i, name)| {
            radio(name, now == Some(i))
                .h(px(26.0))
                .px(px(if i == 0 { 11.0 } else { 9.0 }))
                .on_click(cx.listener(move |f, _, _, cx| f.set_level((i > 0).then_some(i), cx)))
                .child(*name)
        });
        let levels = segments("style-levels", now, levels.collect(), w, cx).role(Role::RadioGroup);
        let levels = line("Level", levels.aria_label("Level of the style in the table"));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(
                None,
                vec![headings.into_any_element(), outline.into_any_element(), entries.into_any_element()],
            ))
            .child(div().px(px(14.0)).text_size(px(12.0)).text_color(theme().quiet).child("Other styles"))
            .child(div().h(px(168.0)).child(self.rows.clone()))
            .child(card(None, vec![levels.into_any_element()]))
            .into_any_element()
    }
}

impl Render for ContentsForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.tab == 0 { self.lines(w, cx) } else { self.sources(w, cx) }
    }
}

impl Form for Entity<ContentsForm> {
    fn tabs(&self, cx: &App) -> &'static [&'static str] {
        if self.read(cx).now.plan.of_figures { &[] } else { &["Lines", "Sources"] }
    }
    fn verb(&self, cx: &App) -> &'static str {
        if self.read(cx).change { "Change" } else { "Insert" }
    }
    fn turn_to(&self, tab: usize, cx: &mut App) {
        self.update(cx, |f, cx| {
            f.tab = tab;
            cx.notify();
        });
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let c = f.asked(cx);
        if c.plan.headings.is_some() {
            f.levels.read(cx).given(cx)?;
        }
        let plan = &c.plan;
        if plan.of_figures && plan.captions.is_none() && plan.styles.is_empty() {
            return Err("Choose the label of the captions.".into());
        }
        let any = plan.headings.is_some() || plan.outline || plan.entries.is_some() || plan.captions.is_some();
        if !any && plan.styles.is_empty() {
            return Err("Nothing goes into the table. Turn on at least one of its sources.".into());
        }
        let (change, titled) = (f.change, f.titled);
        Ok(Some(Deed::change(move |s| if change { s.change_contents(&c) } else { s.insert_contents(&c, titled) })))
    }
}
