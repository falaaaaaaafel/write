//! The dialog for a mark that puts a court case, a law or the like into a table of authorities.
use crate::{
    act::Act,
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, line, switch_line, text_box},
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{
    Entry, Pos,
    authorities::{AuthorityMark, LAST_CATEGORY, category},
    rich::Rich,
};

pub struct CaseForm {
    /// Where the mark is, if there is one already.
    at: Option<Pos>,
    /// What it said at first. A text that stays the same keeps its look.
    begun: AuthorityMark,
    /// The words that are selected.
    words: Option<String>,
    /// What other marks say already.
    known: Vec<AuthorityMark>,
    long: Entity<Field>,
    short: Entity<Field>,
    kind: Entity<Combo>,
    rows: Entity<Rows>,
    everywhere: bool,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for CaseForm {}

impl Focusable for CaseForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.short.focus_handle(cx)
    }
}

/// The names of all categories that there can be.
pub fn categories() -> Vec<SharedString> {
    (1..=LAST_CATEGORY).map(|n| category(n).into()).collect()
}

/// The category with a name, from 1 on.
pub fn category_named(name: &str) -> Option<usize> {
    (1..=LAST_CATEGORY).find(|n| category(*n) == name)
}

impl CaseForm {
    /// For the mark at a place, or for a new one at what is selected.
    pub fn new(desk: Entity<Desk>, at: Option<Pos>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (begun, words, known) = {
            let s = desk.read(cx).session().borrow();
            let here = at.and_then(|at| s.entries_here().into_iter().find(|e| e.0 == at));
            let term = s.selected_term().filter(|_| here.is_none());
            let words = term.as_ref().map(Rich::text);
            let begun = match here {
                Some((_, Entry::Authority(m))) => m,
                _ => AuthorityMark { short: words.clone().unwrap_or_default(), long: term, ..Default::default() },
            };
            let mut known = s.marked_authorities();
            // What it says itself is changed here.
            known.retain(|k| at.is_none() || begun.long.is_none() || !same(&k.short, &begun.short));
            (begun, words, known)
        };
        let texts = [
            (
                "Citation",
                "Baldwin v. Alberti, 58 Wn. 2d 243 (1961)",
                begun.long.as_ref().map(Rich::text).unwrap_or_default(),
            ),
            ("Short citation", "Baldwin v. Alberti", begun.short.clone()),
        ];
        let [long, short] = texts.map(|(name, hint, text)| {
            cx.new(|cx| {
                let mut f = Field::new(name, hint, w, cx);
                f.set(&text, cx);
                f
            })
        });
        let kind = cx.new(|cx| {
            let mut c = Combo::new("Category", categories(), false, Leaving::Forgets, w, cx);
            c.put(category(begun.category.unwrap_or(1)).into(), cx);
            c
        });
        let rows = cx.new(|cx| Rows::new("Citations already marked", cx));
        let mut watch = vec![
            cx.subscribe(&kind, |_, _, _: &Picked, cx| cx.notify()),
            cx.subscribe(&kind, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&rows, |f, _, _: &Chose, cx| f.take_known(cx)),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        watch.extend([&long, &short].map(|b| {
            cx.subscribe(b, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => f.name_typed(cx),
            })
        }));
        let mut form = CaseForm { at, begun, words, known, long, short, kind, rows, everywhere: false, _watch: watch };
        let icon = Some(("scales", theme().violet));
        let row = |k: &AuthorityMark| Row {
            text: k.short.clone().into(),
            icon,
            more: category(k.category.unwrap_or(1)).into(),
            ..Row::default()
        };
        let all = form.known.iter().map(row).collect();
        form.rows.update(cx, |r, cx| r.fill(all, None, "", cx));
        form.name_typed(cx);
        form
    }

    /// What was said already about the authority that has this short name.
    fn told(&self, cx: &App) -> Option<usize> {
        let short = self.short.read(cx).text().trim();
        self.known.iter().position(|k| same(&k.short, short))
    }

    fn name_typed(&mut self, cx: &mut Context<Self>) {
        let on = self.told(cx);
        self.rows.update(cx, |r, cx| r.put(on, cx));
        cx.notify();
    }

    fn take_known(&mut self, cx: &mut Context<Self>) {
        if let Some(k) = self.rows.read(cx).chosen().and_then(|n| self.known.get(n)) {
            let short = k.short.clone();
            self.short.update(cx, |f, cx| f.set(&short, cx));
        }
        cx.notify();
    }

    /// The mark that the form asks for now.
    fn asked(&self, cx: &App) -> AuthorityMark {
        let was = &self.begun;
        let short = self.short.read(cx).text().trim().to_string();
        // One of the marks for an authority says what it is.
        if let Some(n) = self.told(cx) {
            let short = self.known[n].short.clone();
            return AuthorityMark { long: None, short, category: None, paged: was.paged.clone() };
        }
        let now = self.long.read(cx).text().trim().to_string();
        let kept = was.long.clone().filter(|l| l.text().trim() == now);
        let long = kept.or_else(|| Some(Rich::plain(&now)).filter(|l| !l.is_empty()));
        AuthorityMark { long, short, category: category_named(&self.kind.read(cx).value(cx)), paged: was.paged.clone() }
    }
}

/// Whether two short names stand for the same authority.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Render for CaseForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let boxed = |name: &'static str, field: &Entity<Field>, cx: &App| {
            line(name, text_box(field, w, cx).w(px(340.0))).into_any_element()
        };
        let mut lines = vec![boxed("Short citation", &self.short, cx)];
        match self.told(cx).map(|n| &self.known[n]) {
            Some(k) => {
                let quiet = |text: String| {
                    let text = div().w(px(340.0)).px(px(10.0)).text_color(t.quiet).child(text);
                    text.line_clamp(2)
                };
                let long = k.long.as_ref().map(Rich::text).unwrap_or_default();
                lines.push(line("Citation", quiet(long)).into_any_element());
                lines.push(line("Category", quiet(category(k.category.unwrap_or(1)))).into_any_element());
            }
            None => {
                lines.insert(0, boxed("Citation", &self.long, cx));
                lines.push(line("Category", div().w(px(220.0)).child(self.kind.clone())).into_any_element());
            }
        }
        let known = (!self.known.is_empty()).then(|| {
            let rows = div().h(px(116.0)).p(px(6.0)).child(self.rows.clone());
            card(Some("Already marked"), vec![rows.into_any_element()])
        });
        let all = self.at.is_none().then(|| {
            let meaning = "Each place with the selected words or the short citation.";
            let all = switch_line("Everywhere in the document", meaning, Some(self.everywhere));
            let all = all.on_click(cx.listener(|f, _, _, cx| {
                f.everywhere = !f.everywhere;
                cx.notify();
            }));
            card(None, vec![all.into_any_element()])
        });
        div().flex().flex_col().gap(px(12.0)).child(card(None, lines)).children(known).children(all)
    }
}

impl Form for Entity<CaseForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (520.0, None)
    }
    fn verb(&self, cx: &App) -> &'static str {
        match (self.read(cx).at, self.read(cx).everywhere) {
            (Some(_), _) => "Change",
            (None, true) => "Mark All",
            (None, false) => "Mark",
        }
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let mark = f.asked(cx);
        if mark.long.is_none() && f.told(cx).is_none() {
            return Err("Type the citation as it will stand in the table.".into());
        }
        if mark.short.is_empty() {
            return Err("Type a short citation. Marks with the same one belong together.".into());
        }
        let words = f.everywhere.then(|| f.words.clone().unwrap_or_else(|| mark.short.clone()));
        let entry = Entry::Authority(mark);
        Ok(Some(match f.at {
            Some(at) => Deed::change(move |s| s.change_entry(at, &entry)),
            None => Deed::Then(Act::Mark(entry, words)),
        }))
    }
}
