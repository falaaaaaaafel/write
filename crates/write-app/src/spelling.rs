//! Spelling in the window: what knows the words, the tab that leads to it, and what can be done about a mistake.
use crate::{
    act::{Act, Drop, Marks, Mend},
    choices::{choose, settings},
    desk::{Desk, Event},
    files::state_folder,
    kit::{big, group, shelf},
    popup::{Item, Pick},
    size::px,
    theme::theme,
    window::Shell,
};
use gpui::{AnyElement, App, Context, Global, IntoElement, SharedString, div, prelude::*};
use std::{rc::Rc, sync::Arc};
use write_session::{Language, Mistake, Proofreading, Session, Speller, change_own_words, own_words};

/// Knows the words in all windows, with those that the user added.
pub(crate) struct Words(Arc<Speller>);

impl Global for Words {}

pub(crate) fn speller(cx: &mut App) -> Arc<Speller> {
    if !cx.has_global::<Words>() {
        cx.set_global(Words(Arc::default()));
    }
    let speller = cx.global::<Words>().0.clone();
    // Another Write may have added some since the last time.
    own_words(state_folder(cx).as_deref()).iter().for_each(|w| speller.learn(w));
    speller
}

/// How documents are read, by what the user chose.
pub(crate) fn proofreading(cx: &mut App) -> Proofreading {
    Proofreading { speller: speller(cx), guess: settings(cx).checking.guess }
}

impl Desk {
    /// Adds words to the dictionary of the user and takes others out, for all windows and for the next time.
    pub(crate) fn change_words(&mut self, add: &[String], remove: &[String], cx: &mut Context<Self>) {
        let speller = speller(cx);
        remove.iter().for_each(|w| speller.forget(w));
        add.iter().for_each(|w| speller.learn(w));
        if change_own_words(state_folder(cx).as_deref(), add, remove).is_err() {
            let text = "The file with your words could not be changed. Write knows this change until you close it.";
            cx.emit(Event::Problem(text.into()));
        }
        // For those who watch it.
        cx.set_global(Words(speller));
        cx.refresh_windows();
    }
}

/// Why a word is marked.
pub(crate) fn reason(m: &Mistake) -> &'static str {
    match m.language {
        _ if m.again => "The same word twice",
        Language::Indonesian => "Not in the Indonesian dictionary",
        // What is right in one of them can be wrong in the other.
        Language::American => "Not in the English (United States) dictionary",
        Language::British => "Not in the English (United Kingdom) dictionary",
    }
}

/// What can be done about the mistake at the caret. Nobody waits for a menu while a document is read.
pub(crate) fn mistake_menu(s: &Session) -> Vec<Item> {
    let Some(m) = Some(s).filter(|s| s.is_proofread()).and_then(Session::mistake_chosen) else { return vec![] };
    let t = theme();
    let act = |image, tone, name: &'static str, how| Item::act(image, tone, name, Act::Mend(how), true);
    let mut items = vec![Item::Head(reason(&m))];
    if m.again {
        items.push(act("trash", t.rose, "Delete Repeated Word", Mend::Remove));
        items.push(act("skip-forward", t.quiet, "Ignore Once", Mend::IgnoreOnce));
    } else {
        let meant: Vec<SharedString> = s.suggestions(&m).into_iter().map(Into::into).collect();
        if meant.is_empty() {
            items.push(Item::act("swap", t.quiet, "No suggestions", Act::Escape, false));
        }
        items.extend(meant.into_iter().map(|w| Item::act("swap", t.green, w.clone(), Act::Mend(Mend::With(w)), true)));
        items.extend([
            Item::Line,
            act("skip-forward", t.quiet, "Ignore Once", Mend::IgnoreOnce),
            act("eye-slash", t.quiet, "Ignore All", Mend::IgnoreAll),
            act("book-bookmark", t.blue, "Add to Dictionary", Mend::Learn),
            Item::act("translate", t.violet, "Language…", Act::Language, true),
        ]);
    }
    items.push(Item::Line);
    items
}

/// Where mistakes get a mark.
pub(crate) fn mark_items(s: &Session, cx: &App) -> Vec<Item> {
    let now = match (settings(cx).checking.marks, s.hides_mistakes()) {
        (false, _) => Marks::Never,
        (true, true) => Marks::NotHere,
        (true, false) => Marks::AsYouType,
    };
    let all = [(Marks::AsYouType, "As You Type"), (Marks::NotHere, "Not in This Document"), (Marks::Never, "Never")];
    let row = |(marks, name): (Marks, &'static str)| {
        let face = move || div().child(name).into_any_element();
        Item::Row(Pick {
            name: name.into(),
            face: Rc::new(face),
            act: Act::MarkMistakes(marks),
            more: None,
            on: now == marks,
        })
    };
    all.map(row).into()
}

impl Shell {
    pub(crate) fn review_tab(&self) -> AnyElement {
        let t = theme();
        let row = |d: gpui::Div| d.flex().gap(px(2.0));
        shelf()
            .child(group(
                "Spelling",
                row(div())
                    .child(big("text-a-underline", t.blue, "Check Spelling", Act::Spelling, true))
                    .child(self.opener("wave-sine", t.rose, Drop::Marks))
                    .child(big("book-bookmark", t.amber, "Dictionary…", Act::Dictionary, true)),
            ))
            .child(group("Language", big("translate", t.violet, "Language…", Act::Language, true)))
            .into_any_element()
    }

    /// Marks mistakes in all documents, in all but this one, or in none.
    pub(crate) fn mark_mistakes(&mut self, marks: Marks, cx: &mut Context<Self>) {
        choose(cx, |s| s.checking.marks = marks != Marks::Never);
        let hide = marks == Marks::NotHere;
        let Some((desk, _)) = self.desk.as_ref().filter(|_| marks != Marks::Never) else { return };
        desk.update(cx, |d, cx| {
            if d.session().borrow().hides_mistakes() != hide {
                d.tell(cx, |s| s.hide_mistakes(hide));
            }
        });
    }
}
