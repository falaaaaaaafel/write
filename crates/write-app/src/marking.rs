//! Marks for indexes and tables of authorities: their buttons, what the menu offers for them, and what the window
//! says once something is marked, as nothing of it shows on the page.
use crate::{
    act::Act,
    kit::{big, group, icon, island, low, stack},
    popup::Item,
    size::px,
    theme::theme,
    window::Shell,
};
use gpui::{
    App, Context, Div, IntoElement, PathPromptOptions, Role, SharedString, Stateful, Task, Window, div, prelude::*,
};
use std::time::Duration;
use write_doc::Entry;
use write_session::{Error, Listing, Session};

/// How long the window says what was marked.
const SAID: Duration = Duration::from_secs(6);
/// The most letters of an entry in a menu.
const NAMED: usize = 28;
/// The most marks at one place that the menu offers.
const OFFERED: usize = 4;

/// What was just done, for a while.
pub struct Told {
    text: SharedString,
    _until: Task<()>,
}

/// What a mark is about, as the text calls it.
fn name_of(e: &Entry) -> String {
    match e {
        Entry::Index(m) => m.path.first().map(|t| t.text.text()).unwrap_or_default(),
        Entry::Authority(m) => m.short.clone(),
    }
}

fn list_for(e: &Entry) -> &'static str {
    match e {
        Entry::Index(_) => "the index",
        Entry::Authority(_) => "the table of authorities",
    }
}

/// How many places were marked. There can be none, or all of them can have been marked before.
fn counted(places: usize, list: &str) -> String {
    match places {
        0 => "There are no more places with these words to mark".into(),
        1 => format!("1 place is marked for {list}"),
        _ => format!("{places} places are marked for {list}"),
    }
}

impl Shell {
    pub(crate) fn index_group(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let here = self.session(cx, |s| (s.can_mark(), s.index().is_some(), s.takes_contents()));
        let (marks, inside, takes) = here.unwrap_or_default();
        let name = if inside { "Change Index…" } else { "Insert Index…" };
        let rest = stack()
            .child(low("text-columns", t.blue, name, Act::Index, takes || inside))
            .child(low("arrows-clockwise", t.green, "Update Index", Act::UpdateList, inside))
            .child(low("file-magnifying-glass", t.amber, "Mark from File…", Act::MarkFromFile, true));
        let mark = big("tag", t.amber, "Mark Entry…", Act::MarkEntry(None), marks);
        group("Index", div().flex().gap(px(2.0)).child(mark).child(rest))
    }

    pub(crate) fn authorities_group(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let here = self.session(cx, |s| (s.can_mark(), s.authorities().is_some(), s.takes_contents()));
        let (marks, inside, takes) = here.unwrap_or_default();
        let rest = stack()
            .child(low("gavel", t.violet, "Table of Authorities…", Act::Authorities, takes || inside))
            .child(low("arrows-clockwise", t.green, "Update Authorities", Act::UpdateList, inside));
        let mark = big("scales", t.violet, "Mark Citation…", Act::MarkCitation(None), marks);
        group("Table of Authorities", div().flex().gap(px(2.0)).child(mark).child(rest))
    }

    /// Whether something can be marked where the caret is.
    pub(crate) fn may_mark(&self, cx: &App) -> bool {
        self.session(cx, |s| s.can_mark()) == Some(true)
    }

    /// Marks what is selected, or these words wherever they are.
    pub(crate) fn mark(&mut self, e: &Entry, everywhere: Option<&str>, w: &mut Window, cx: &mut Context<Self>) {
        let done = self.mark_with(cx, |s| match everywhere {
            Some(words) => s.mark_all(e, words),
            None => s.mark_entry(e).map(|()| 1),
        });
        let text = match (done, everywhere) {
            (None, _) => return,
            (Some(places), Some(_)) => counted(places, list_for(e)),
            (Some(_), None) => format!("“{}” is marked for {}", short(&name_of(e)), list_for(e)),
        };
        self.tell(text, w, cx);
    }

    fn mark_with(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session) -> Result<usize, Error>) -> Option<usize> {
        self.desk().cloned()?.update(cx, |d, cx| d.edit(cx, f))
    }

    /// Lets the user choose a file with a list of words, and marks these for the index.
    pub(crate) fn mark_from_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Mark".into()),
        });
        cx.spawn_in(w, async move |me, cx| {
            let answer = answer.await;
            let _ = me.update_in(cx, |me, w, cx| match answer {
                Ok(Ok(Some(files))) => {
                    let Some(file) = files.first() else { return };
                    if let Some(places) = me.mark_with(cx, |s| s.mark_from(file)) {
                        me.tell(counted(places, "the index"), w, cx);
                    }
                }
                Ok(Err(e)) => me.no_chooser(e, cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Says for a while what was done.
    fn tell(&mut self, text: String, w: &mut Window, cx: &mut Context<Self>) {
        let until = cx.spawn_in(w, async move |me, cx| {
            cx.background_executor().timer(SAID).await;
            let _ = me.update(cx, |me, cx| {
                me.told = None;
                cx.notify();
            });
        });
        self.told = Some(Told { text: text.into(), _until: until });
        cx.notify();
    }

    /// What was just done, beside what the window says about the document.
    pub(crate) fn told(&self) -> Option<Stateful<Div>> {
        let text = self.told.as_ref()?.text.clone();
        let words = div().min_w_0().truncate().child(text.clone());
        let done = island(17.0).id("told").role(Role::Status).aria_label(text).min_w_0().px(px(12.0)).gap(px(7.0));
        Some(done.child(icon("check-circle", 16.0, theme().green)).child(words))
    }
}

/// The first letters of a name.
fn short(name: &str) -> String {
    match name.char_indices().nth(NAMED) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.into(),
    }
}

/// What can be done with the marks at the caret, and with the list that it is in, such as an index.
pub fn mark_menu(s: &Session) -> Vec<Item> {
    let t = theme();
    let mut items = Vec::new();
    for (at, e) in s.entries_here().into_iter().take(OFFERED) {
        let (sign, tone, edit) = match e {
            Entry::Index(_) => ("tag", t.amber, Act::MarkEntry(Some(at))),
            Entry::Authority(_) => ("scales", t.violet, Act::MarkCitation(Some(at))),
        };
        let name = short(&name_of(&e));
        items.push(Item::act(sign, tone, format!("Edit Mark “{name}”…"), edit, true));
        items.push(Item::act("trash", t.rose, format!("Delete Mark “{name}”"), Act::DeleteMark(at), true));
    }
    let list = match s.list_here() {
        Some(Listing::Contents) => Some(("Update Table", "Change This Table…", Act::ChangeContents, None)),
        Some(Listing::Index) => Some(("Update Index", "Change Index…", Act::Index, Some("Remove Index"))),
        Some(Listing::Authorities) => {
            Some(("Update Table", "Change This Table…", Act::Authorities, Some("Remove This Table")))
        }
        None => None,
    };
    if !items.is_empty() {
        items.push(Item::Line);
    }
    if let Some((update, change, how, remove)) = list {
        items.push(Item::act("arrows-clockwise", t.green, update, Act::UpdateList, true));
        items.push(Item::act("sliders-horizontal", t.blue, change, how, true));
        items.extend(remove.map(|name| Item::act("trash", t.rose, name, Act::RemoveList, true)));
        items.push(Item::Line);
    }
    items
}
