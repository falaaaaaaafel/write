//! The dialog for tables of authorities, one for each category or for one of them.
use crate::{
    amount::Confirmed,
    case_form::{categories, category_named},
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    kit::{card, line, switch_line},
    references::leaders,
    runs,
    size::px,
    theme::on_page,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{
    Authorities,
    authorities::{AuthorityPlan, category},
    index::IndexLine,
};
use write_session::Session;

/// All categories that something is marked for, each in a table of its own.
const ALL: &str = "All";
/// How many lines a table shows beforehand.
const SHOWN: usize = 9;

pub struct AuthoritiesForm {
    desk: Entity<Desk>,
    /// Whether it is about the table at the caret and not about new ones.
    change: bool,
    now: Authorities,
    /// The categories that something is marked for.
    used: Vec<usize>,
    kind: Entity<Combo>,
    /// How they will begin.
    first: Vec<IndexLine>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for AuthoritiesForm {}

impl Focusable for AuthoritiesForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.kind.focus_handle(cx)
    }
}

/// Lines for a table that would have none yet.
fn samples(plan: &AuthorityPlan) -> Vec<IndexLine> {
    let line = |level, text: String| IndexLine::plain(level, &text);
    let title = plan.heading.then(|| line(0, category(plan.category)));
    let row =
        |name: &str, pages: &str| line(1, format!("{name}{}{pages}", plan.before_page.as_deref().unwrap_or("\t")));
    let often = if plan.passim { "passim" } else { "2, 3, 5, 8, 9" };
    title.into_iter().chain([row("First citation", "1"), row("Second citation", often)]).collect()
}

impl AuthoritiesForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (here, used) = {
            let s = desk.read(cx).session().borrow();
            (s.authorities(), s.categories())
        };
        let change = here.is_some();
        // As in Word.
        let usual = AuthorityPlan { heading: true, passim: true, ..AuthorityPlan::default() };
        let now = here.unwrap_or(Authorities { plan: usual, leader: Some('.') });
        let all = !change && !used.is_empty();
        let name: SharedString = if all { ALL.into() } else { category(now.plan.category).into() };
        let names = all.then(|| ALL.into()).into_iter().chain(categories()).collect();
        let kind = cx.new(|cx| {
            let mut c = Combo::new("Category", names, false, Leaving::Forgets, w, cx);
            c.put(name, cx);
            c
        });
        let watch = vec![
            cx.subscribe(&kind, |f, _, _: &Picked, cx| f.look(cx)),
            cx.subscribe(&kind, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        let mut form = AuthoritiesForm { desk, change, now, used, kind, first: vec![], _watch: watch };
        form.look(cx);
        form
    }

    /// The tables that the form asks for now.
    fn asked(&self, cx: &App) -> Vec<Authorities> {
        let of =
            |n: usize| Authorities { plan: AuthorityPlan { category: n, ..self.now.plan.clone() }, ..self.now.clone() };
        match category_named(&self.kind.read(cx).value(cx)) {
            Some(n) => vec![of(n)],
            None => self.used.iter().map(|n| of(*n)).collect(),
        }
    }

    /// Looks at how they will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let tables = self.asked(cx);
        let s = self.desk.read(cx).session().borrow();
        self.first = tables.iter().flat_map(|t| s.authority_lines(&t.plan, SHOWN)).take(SHOWN).collect();
        drop(s);
        cx.notify();
    }

    fn turn(&mut self, change: impl FnOnce(&mut Authorities), cx: &mut Context<Self>) {
        change(&mut self.now);
        self.look(cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn sheet(&self) -> AnyElement {
        let faint = self.first.is_empty();
        let own = if faint { samples(&self.now.plan) } else { vec![] };
        let lines = if faint { &own } else { &self.first };
        let paper = runs::sheet(11.0).size_full().overflow_hidden().p(px(14.0));
        let paper = paper.when(faint, |d| d.text_color(on_page().quiet));
        let paper = paper.child(runs::index_lines(lines, self.now.leader, 11.0));
        runs::preview("Preview of the table", lines, paper).into_any_element()
    }
}

impl Render for AuthoritiesForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let plan = &self.now.plan;
        let passim = "Writes “passim” in place of the page numbers.";
        let passim = switch_line("Passim for five pages or more", passim, Some(plan.passim))
            .on_click(cx.listener(|f, _, _, cx| f.turn(|t| t.plan.passim = !t.plan.passim, cx)));
        let looks = "Italics and the like, as they were in the text when it was marked.";
        let looks = switch_line("Original formatting", looks, Some(!plan.plain))
            .on_click(cx.listener(|f, _, _, cx| f.turn(|t| t.plan.plain = !t.plan.plain, cx)));
        let mut lines = vec![
            line("Category", div().w(px(220.0)).child(self.kind.clone())).into_any_element(),
            passim.into_any_element(),
            looks.into_any_element(),
        ];
        if plan.before_page.is_none() {
            let take = |f: &mut Self, l, cx: &mut Context<Self>| f.turn(|t| t.leader = l, cx);
            lines.push(leaders(self.now.leader, take, w, cx).into_any_element());
        }
        div().flex().flex_col().gap(px(12.0)).child(self.sheet()).child(card(None, lines))
    }
}

impl Form for Entity<AuthoritiesForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn verb(&self, cx: &App) -> &'static str {
        if self.read(cx).change { "Change" } else { "Insert" }
    }
    fn size(&self) -> (f32, Option<f32>) {
        (560.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let (change, tables) = (self.read(cx).change, self.read(cx).asked(cx));
        Ok(Some(Deed::change(move |s: &mut Session| match tables.first() {
            Some(t) if change => s.change_authorities(t),
            _ => s.insert_authorities(&tables),
        })))
    }
}
