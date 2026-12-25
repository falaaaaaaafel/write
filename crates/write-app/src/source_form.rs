//! The sources of the document: finds them, takes in new ones from files and from doi.org, and tells when the list of
//! sources has them. All of it happens at once.
use crate::{
    act::Act,
    amount::Confirmed,
    citations::{Shown, long_name, sign},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, card, line, radio, search_box, segments, text_box},
    net::{self, Fault, Places},
    rows::{Chose, Row, Rows},
    runs::{entries, plain, sheet},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, PathPromptOptions,
    Render, Role, SharedString, Subscription, Task, Window, div, prelude::*,
};
use write_cite::{Cite, Run, doi_in};
use write_doc::{Listed, Source};
use write_session::{Error, Imported, Session};

/// When the list has a source.
const WHEN: [(&str, Listed); 3] = [("When Cited", Listed::Cited), ("Always", Listed::Always), ("Never", Listed::Never)];

pub struct SourceForm {
    desk: Entity<Desk>,
    /// The citation that waits for a source.
    cites: Option<Vec<Cite>>,
    sources: Shown,
    find: Entity<Field>,
    rows: Entity<Rows>,
    doi: Entity<Field>,
    /// What came of the last thing that was asked for, and whether it went wrong.
    told: Option<(bool, SharedString)>,
    /// Set while doi.org is asked.
    asking: Option<Task<()>>,
    /// The chosen source as the list has it.
    entry: Vec<Run>,
    then: Option<Act>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for SourceForm {}

impl Focusable for SourceForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.focus_handle(cx)
    }
}

/// So many of something, in words.
fn count(n: usize, one: &str, more: &str) -> String {
    if n == 1 { one.into() } else { more.replace("{n}", &n.to_string()) }
}

/// What came of a file, or of a DOI.
fn told(all: &Imported) -> String {
    let mut out = vec![match (all.new, all.known) {
        (0, 1) => "The document has this source already.".to_string(),
        (0, known) => format!("The document has all of these {known} sources already."),
        (new, _) => count(new, "Added a source.", "Added {n} sources."),
    }];
    if all.new > 0 && all.known > 0 {
        out.push(count(all.known, "The document had one of them already.", "The document had {n} of them already."));
    }
    let named = |names: &[String]| {
        let more = names.len().saturating_sub(5);
        let first = names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        if more == 0 { first } else { format!("{first} and {more} more") }
    };
    if !all.bad.is_empty() {
        out.push(format!("These could not be read: {}.", named(&all.bad)));
    }
    if !all.partly.is_empty() {
        out.push(format!("Look over these, as a part of them could not be read: {}.", named(&all.partly)));
    }
    out.join(" ")
}

/// Why nothing came from doi.org.
fn why(fault: Fault, doi: &str) -> String {
    match fault {
        Fault::Unknown => format!("Nobody has the DOI {doi}. Look whether it is written right."),
        Fault::Untold => format!("doi.org does not say what is behind {doi}. Type the source in with New Source."),
        _ => "doi.org could not be reached. Look whether this computer is on the internet, and try again.".into(),
    }
}

impl SourceForm {
    pub fn new(
        desk: Entity<Desk>,
        on: Option<&str>,
        cites: Option<Vec<Cite>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let find = cx.new(|cx| Field::new("Find a source", "Name, year or title", w, cx));
        let rows = cx.new(|cx| Rows::new("Sources", cx));
        let doi = cx.new(|cx| Field::new("DOI", "10.1000/182", w, cx));
        let watch = vec![
            cx.subscribe(&find, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => f.enter(cx),
                Typed::Step(down) => f.rows.update(cx, |r, cx| r.step(if *down { 1 } else { -1 }, cx)),
                Typed::Changed(_) => f.sift(cx),
                Typed::Left => cx.notify(),
            }),
            cx.subscribe(&rows, |f, _, _: &Chose, cx| f.look(cx)),
            cx.subscribe(&rows, |f, _, _: &Confirmed, cx| f.enter(cx)),
            cx.subscribe(&doi, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => f.look_up(cx),
                _ => cx.notify(),
            }),
        ];
        let (told, asking, entry, then) = (None, None, vec![], None);
        let sources = Shown::new(vec![]);
        let mut form = SourceForm { desk, cites, sources, find, rows, doi, told, asking, entry, then, _watch: watch };
        form.list(on, cx);
        form
    }

    /// Lists the sources that there are now, with one of them chosen.
    fn list(&mut self, on: Option<&str>, cx: &mut Context<Self>) {
        self.sources = Shown::new(self.desk.read(cx).session().borrow().sources());
        self.show(on, cx);
    }

    fn sift(&mut self, cx: &mut Context<Self>) {
        let on = self.chosen(cx).map(|s| s.key.clone());
        self.show(on.as_deref(), cx);
    }

    fn show(&mut self, on: Option<&str>, cx: &mut Context<Self>) {
        let text = self.find.read(cx).text().trim().to_string();
        self.sources.sift(&text);
        let t = theme();
        let row = |i: &usize| {
            let s = &self.sources.all[*i];
            let more = match s.cited {
                0 => "not cited".into(),
                n => count(n, "cited once", "cited {n} times"),
            };
            Row { text: long_name(&s.data).into(), icon: Some(sign(t, &s.data)), more: more.into(), ..Row::default() }
        };
        let rows: Vec<Row> = self.sources.seen.iter().map(row).collect();
        let on = on.and_then(|k| self.sources.place(k)).or_else(|| (!rows.is_empty()).then_some(0));
        let none = match self.sources.all.is_empty() {
            true => "There are no sources yet. Import a file from a reference manager, look up a DOI, or type one in."
                .into(),
            false => format!("No source has “{text}” in it."),
        };
        self.rows.update(cx, |r, cx| r.fill(rows, on, none, cx));
        self.look(cx);
    }

    fn chosen(&self, cx: &App) -> Option<&Source> {
        self.sources.find(self.sources.key(self.rows.read(cx).chosen()?)?)
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let data = self.chosen(cx).map(|s| s.data.clone());
        let session = self.desk.read(cx).session().clone();
        self.entry = data.map(|d| session.borrow_mut().preview_source(&d)).unwrap_or_default();
        cx.notify();
    }

    fn go(&mut self, act: Act, cx: &mut Context<Self>) {
        self.then = Some(act);
        cx.emit(Confirmed);
    }

    /// What Enter does with the chosen source: it is cited if a citation waits for one.
    fn enter(&mut self, cx: &mut Context<Self>) {
        match self.chosen(cx).map(|s| s.key.clone()) {
            Some(key) if self.cites.is_none() => self.go(Act::EditSource(Some(key), None), cx),
            _ => cx.emit(Confirmed),
        }
    }

    /// Changes the document at once, and tells when that fails.
    fn change<T>(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> Result<T, Error>) -> Option<T> {
        let done = self.desk.update(cx, |d, cx| d.show(false, cx, f));
        self.told = done.as_ref().err().map(|e| (true, e.to_string().into()));
        cx.notify();
        done.ok()
    }

    fn import(&mut self, file: &[u8], cx: &mut Context<Self>) {
        let known: Vec<String> = self.sources.all.iter().map(|s| s.key.clone()).collect();
        if let Some(all) = self.change(cx, |s| s.import_sources(file)) {
            self.told = Some((false, told(&all).into()));
            self.find.update(cx, |f, cx| f.set("", cx));
            let new = self.desk.read(cx).session().borrow().sources();
            let new = new.iter().find(|s| !known.contains(&s.key)).map(|s| s.key.clone());
            let on = new.or_else(|| self.chosen(cx).map(|s| s.key.clone()));
            self.list(on.as_deref(), cx);
        }
    }

    fn ask_for_file(&mut self, cx: &mut Context<Self>) {
        let wants =
            PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Import".into()) };
        let answer = cx.prompt_for_paths(wants);
        cx.spawn(async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |me, cx| match answer {
                Ok(Ok(Some(paths))) => match paths.first().map(std::fs::read) {
                    Some(Ok(file)) => me.import(&file, cx),
                    Some(Err(e)) => me.tell(format!("The file could not be read: {e}."), cx),
                    None => {}
                },
                Ok(Err(e)) => {
                    log::error!("no window for choosing a file: {e:#}");
                    me.tell("The window for choosing a file could not be shown.".into(), cx);
                }
                _ => {}
            });
        })
        .detach();
    }

    /// Tells that something went wrong.
    fn tell(&mut self, text: String, cx: &mut Context<Self>) {
        self.told = Some((true, text.into()));
        cx.notify();
    }

    /// Asks doi.org about the DOI in the box.
    fn look_up(&mut self, cx: &mut Context<Self>) {
        let text = self.doi.read(cx).text().to_string();
        let Some(doi) = doi_in(&text) else {
            return self.tell("Type a DOI, such as 10.1000/182. It often stands on the first page.".into(), cx);
        };
        self.told = None;
        let place = Places::of(cx).doi;
        let answer = cx.background_spawn({
            let doi = doi.clone();
            async move { net::look_up(&place, &doi) }
        });
        self.asking = Some(cx.spawn(async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |me, cx| {
                me.asking = None;
                match answer {
                    Ok(file) => {
                        me.import(&file, cx);
                        me.doi.update(cx, |f, cx| f.set("", cx));
                    }
                    Err(fault) => me.tell(why(fault, &doi), cx),
                }
            });
        }));
        cx.notify();
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.chosen(cx).map(|s| s.key.clone()) else { return };
        let at = self.rows.read(cx).chosen().unwrap_or(0);
        let next = self.sources.key(at + 1).or_else(|| self.sources.key(at.checked_sub(1)?)).map(str::to_string);
        if self.change(cx, |s| s.remove_source(&key)).is_some() {
            self.list(next.as_deref(), cx);
        }
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// What there is to know about the chosen source, and to do with it.
    fn about(&self, w: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = self.chosen(cx)?;
        let (key, cited, t) = (s.key.clone(), s.cited > 0, theme());
        let paper = sheet(13.0).id("entry").role(Role::Note).aria_label(plain(&self.entry));
        let paper = paper.debug_selector(|| "entry".into()).p(px(13.0)).rounded(px(16.0));
        let paper = paper.child(match self.entry.is_empty() {
            true => div().text_color(t.quiet).child("The citation style of this document has no list of sources."),
            false => entries(std::slice::from_ref(&self.entry), 13.0),
        });
        let now = self.desk.read(cx).session().borrow().listed_source(&key);
        let when = now.map(|now| {
            let at = WHEN.iter().position(|(_, l)| *l == now);
            let parts = WHEN.iter().map(|(name, listed)| {
                let key = key.clone();
                radio(name, now == *listed)
                    .h(px(26.0))
                    .px(px(13.0))
                    .child(*name)
                    .on_click(cx.listener(move |f, _, _, cx| _ = f.change(cx, |s| s.list_source(&key, *listed))))
            });
            let parts = segments("source-listed", at, parts.collect(), w, cx).role(Role::RadioGroup);
            line("In the list of sources", parts.aria_label("In the list of sources")).into_any_element()
        });
        let edit = {
            let act = Act::EditSource(Some(key), self.cites.clone());
            button("Edit…", false).on_click(cx.listener(move |f, _, _, cx| f.go(act.clone(), cx)))
        };
        let remove = (!cited).then(|| {
            let remove = button("Remove", false).text_color(t.danger);
            remove.on_click(cx.listener(|f, _, _, cx| f.remove(cx)))
        });
        let what = div().flex().gap(px(8.0)).child(edit).children(remove);
        let all = div().flex().flex_col().gap(px(10.0)).child(paper);
        Some(all.children(when.map(|l| card(None, vec![l]))).child(what).into_any_element())
    }
}

impl Render for SourceForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let new = button("New Source…", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| {
            let act = Act::EditSource(None, f.cites.clone());
            f.go(act, cx)
        }));
        let file = button("Import File…", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| f.ask_for_file(cx)));
        let asking = self.asking.is_some();
        let look = button(if asking { "Looking Up…" } else { "Look Up" }, false).h(px(30.0));
        let look = if asking { look.opacity(0.6) } else { look.on_click(cx.listener(|f, _, _, cx| f.look_up(cx))) };
        let doi = div().flex().gap(px(8.0)).child(text_box(&self.doi, w, cx).w(px(250.0))).child(look);
        let doi = line("DOI", doi).into_any_element();
        // It is there before it says something, so that a screen reader hears of that.
        let says = self.told.clone().unwrap_or_default();
        let told = div()
            .id("told")
            .role(if says.0 { Role::Alert } else { Role::Status })
            .aria_label(says.1.clone())
            .debug_selector(|| "told".into())
            .when(!says.1.is_empty(), |d| d.px(px(14.0)).pt(px(8.0)))
            .text_color(if says.0 { t.danger } else { t.quiet })
            .child(says.1);
        let about = self.about(w, cx);
        let asks = div().px(px(14.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.quiet);
        let asks = asks.child("Look Up asks doi.org on the internet about this DOI, and sends nothing else.");
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().flex().gap(px(8.0)).child(search_box(&self.find, w, cx).flex_1()).child(new).child(file))
            .child(div().h(px(206.0)).child(self.rows.clone()))
            .children(about)
            .child(card(None, vec![doi]))
            .child(div().child(asks).child(told))
    }
}

impl Form for Entity<SourceForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (600.0, None)
    }
    fn at_once(&self) -> bool {
        true
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        if let Some(act) = f.then.clone() {
            return Ok(Some(Deed::Then(act)));
        }
        let Some(mut cites) = f.cites.clone() else { return Ok(None) };
        // What was chosen here goes to where a source is missing.
        if let (Some(c), Some(s)) = (cites.iter_mut().find(|c| c.id.is_empty()), f.chosen(cx)) {
            c.id = s.key.clone();
        }
        Ok(Some(Deed::Then(Act::Cite(Some(cites)))))
    }
    fn back(&self, cx: &App) -> Option<Act> {
        self.read(cx).cites.clone().map(|c| Act::Cite(Some(c)))
    }
}
