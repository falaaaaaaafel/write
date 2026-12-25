//! Opening, saving and closing the document of a window, and copies in case Write stops.
use crate::{
    act::{Act, After, Named},
    assets::{font_folder, font_problem},
    desk::Desk,
    finder::Finder,
    nav::Nav,
    popup::{Question, Weight},
    rulers::Rulers,
    spelling_panel::SpellingPanel,
    window::{Shell, open_window},
};
use gpui::{App, AppContext, Context, Focusable, Global, PathPromptOptions, Task, Window};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};
use write_doc::{Paper, Snapshot, language_for};
use write_layout::fonts::Fonts;
use write_session::{Error, Lost, Safety, Saved, Session, guarded, session_name};

const PORTAL: &str = "It comes from a desktop portal, such as xdg-desktop-portal-kde or xdg-desktop-portal-gtk, \
                      which has to be installed and running.";

/// What kind of error it is, without the name of the file.
pub(crate) fn kind(e: &Error) -> String {
    match e {
        Error::Unreadable(_, e) | Error::NotSaved(_, e) => format!("{e}"),
        Error::Damaged(_, e) | Error::Edit(e) => format!("{e}"),
        e => format!("{e:?}").split('(').next().unwrap_or_default().to_string(),
    }
}

/// How long after a change a copy is kept.
const KEEP_AFTER: Duration = Duration::from_secs(20);

/// While this is set, only the fonts that come with Write are used, so that a window looks the same on
/// every computer. Tests ask for it.
pub struct OwnFonts;

impl Global for OwnFonts {}

/// Where Write keeps its own notes, such as the list of recent files. Tests choose another place.
pub struct State(pub PathBuf);

impl Global for State {}

/// `None` for a user without a home. A folder for everyone is no place for what is private.
pub fn state_folder(cx: &App) -> Option<PathBuf> {
    if let Some(s) = cx.try_global::<State>() {
        return Some(s.0.clone());
    }
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local/state")));
    base.map(|b| b.join("write-app"))
}

/// What the computer says about where it is used, for `what` or else for everything.
fn locale(what: &str, cx: &App) -> Option<String> {
    // What is tested does not depend on where that is done.
    let names = if cx.has_global::<State>() { &[][..] } else { &["LC_ALL", what, "LANG"] };
    names.iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty()))
}

pub(crate) fn paper(cx: &App) -> Paper {
    locale("LC_PAPER", cx).map_or(Paper::A4, |l| Paper::for_locale(&l))
}

/// The language that new documents are in.
fn language(cx: &App) -> String {
    language_for(&locale("LC_MESSAGES", cx).unwrap_or_default())
}

/// The folder that a window for choosing a new file starts in.
fn documents() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let home = home.unwrap_or_else(|| ".".into());
    Some(home.join("Documents")).filter(|d| d.is_dir()).unwrap_or(home)
}

/// What was left behind when Write stopped, as long as nobody decided about it.
struct Left(Vec<Lost>);

impl Global for Left {}

pub(crate) fn lost(cx: &App) -> Option<&Lost> {
    cx.try_global::<Left>()?.0.first()
}

/// A time that has passed, in words.
pub(crate) fn ago(time: SystemTime) -> String {
    let minutes = time.elapsed().map_or(0, |d| d.as_secs() / 60);
    let some = |n: u64, what: &str| if n == 1 { format!("1 {what} ago") } else { format!("{n} {what}s ago") };
    match minutes {
        0 => "a moment ago".into(),
        1..60 => some(minutes, "minute"),
        60..1440 => some(minutes / 60, "hour"),
        _ => some(minutes / 1440, "day"),
    }
}

/// A save that was asked for.
pub(crate) struct Request {
    to: Option<PathBuf>,
    force: bool,
    after: After,
}

/// The copy of what is not saved yet.
#[derive(Default)]
pub(crate) struct Keeping {
    safety: Option<Arc<Safety>>,
    work: Option<Task<()>>,
    /// What the copy holds.
    kept: Option<Arc<Snapshot>>,
}

impl Keeping {
    /// Nobody will want the copy: the document was saved, or the user is done with it.
    pub(crate) fn give_up(&self) {
        if let Some(s) = &self.safety {
            s.give_up();
        }
    }
}

/// The first name like this in the folder that no file has.
fn free_path(folder: &Path, name: &str) -> PathBuf {
    let name = Path::new(name);
    let (stem, ext) = (name.file_stem().unwrap_or_default(), name.extension().unwrap_or("docx".as_ref()));
    let numbered = |n: u32| match n {
        1 => folder.join(format!("{}.{}", stem.display(), ext.display())),
        _ => folder.join(format!("{} {n}.{}", stem.display(), ext.display())),
    };
    (1..).map(numbered).find(|p| !p.exists()).expect("some name is free")
}

/// Kinds of damaged parts, in words for the user.
fn part_names(kinds: &[&str]) -> String {
    let names: Vec<&str> = kinds
        .iter()
        .map(|k| match *k {
            "numbering" => "lists",
            "header" => "headers",
            "footer" => "footers",
            k => k,
        })
        .collect();
    match names.split_last() {
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

impl Shell {
    pub(crate) fn session<T>(&self, cx: &App, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
        self.desk.as_ref().map(|(d, _)| f(&mut d.read(cx).session().borrow_mut()))
    }

    // --- Opening --------------------------------------------------------------------------------

    /// Opens a file in this window, or an empty document. Reading and laying out happen in the background.
    pub(crate) fn start(&mut self, file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_global::<Left>() {
            let left = state_folder(cx).map(|f| Safety::lost(&f.join("recovery"))).unwrap_or_default();
            cx.set_global(Left(left));
        }
        self.opening = file.as_deref().map(|f| session_name(f).into());
        let (paper, language) = (paper(cx), language(cx));
        self.load(window, cx, None, move |fonts| match file {
            Some(f) => Session::open(&f, fonts),
            None => guarded("Untitled", || Ok(Session::blank(paper, &language, fonts))),
        });
    }

    fn load(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        from: Option<Lost>,
        f: impl FnOnce(Fonts) -> Result<Session, Error> + Send + 'static,
    ) {
        self.problem = None;
        // What is typed now is not for the document that is about to go.
        window.focus(&self.focus, cx);
        let installed = !cx.has_global::<OwnFonts>();
        let work = cx.background_spawn(async move { f(Fonts::new(&font_folder(), installed)) });
        self.work = Some(cx.spawn_in(window, async move |me, cx| {
            let result = work.await;
            let _ = me.update_in(cx, |me, w, cx| me.finish(result, from, w, cx));
        }));
        cx.notify();
    }

    fn finish(&mut self, result: Result<Session, Error>, from: Option<Lost>, w: &mut Window, cx: &mut Context<Self>) {
        self.opening = None;
        match result {
            Ok(session) => {
                if let Some(p) = session.path() {
                    self.recent.add(p);
                }
                let unread = part_names(session.unread());
                if !unread.is_empty() {
                    let name = session.name();
                    log::warn!("damaged parts: {unread}");
                    let text = format!(
                        "Some parts of “{name}” are damaged and could not be read: {unread}. Save under \
                         another name to keep the original as it is."
                    );
                    self.problem = Some(text.into());
                } else if let Some(text) = font_problem() {
                    self.problem = Some(text);
                }
                // What Zotero does belongs to the document before.
                self.zotero = None;
                let old = session.asks_for_update().then(|| session.name());
                let desk = cx.new(|cx| Desk::new(session, w, cx));
                desk.update(cx, |d, cx| {
                    d.show_structure(self.show_structure, cx);
                    d.heed(cx);
                });
                let nav = cx.new(|cx| Nav::new(desk.clone(), cx));
                self.home.offer_fonts(&desk, cx);
                self.finder = Some(cx.new(|cx| Finder::new(desk.clone(), w, cx)));
                self.spelling = Some(cx.new(|cx| SpellingPanel::new(desk.clone(), w, cx)));
                w.focus(&desk.focus_handle(cx), cx);
                self.watch =
                    vec![cx.observe(&desk, |me, _, cx| me.on_change(cx)), cx.subscribe_in(&desk, w, Self::on_desk)];
                self.rulers = Some(cx.new(|cx| Rulers::new(desk.clone(), cx)));
                (self.desk, self.safe) = (Some((desk, nav)), false);
                self.follow_caret(cx);
                self.guard(cx);
                if let Some(lost) = from {
                    // There must be a new copy before the old one goes.
                    self.keep(cx, Some(lost));
                }
                self.name_window(w, cx);
                if let Some(name) = old {
                    let text = "This document asks for its fields to be updated, such as page numbers, references \
                                and the table of contents. What they show now may be out of date.";
                    let answers =
                        vec![("Update", Act::UpdateAll, Weight::Main), ("Not Now", Act::Escape, Weight::Other)];
                    self.question = Some(Question::new(format!("Update “{name}”?"), text, answers, w, cx));
                }
            }
            Err(e) => {
                log::error!("opening: {}", kind(&e));
                self.problem = Some(e.to_string().into());
                // What could not be brought back is offered again.
                if let Some(lost) = from {
                    cx.global_mut::<Left>().0.insert(0, lost);
                }
                // There is always a document to work with.
                if self.desk.is_none() {
                    let problem = self.problem.take();
                    self.start(None, w, cx);
                    self.problem = problem;
                } else {
                    self.leave(w, cx);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn ask_for_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn_in(window, async move |me, cx| {
            let answer = answer.await;
            let _ = me.update_in(cx, |me, w, cx| match answer {
                Ok(Ok(Some(paths))) => {
                    if let Some(p) = paths.into_iter().next() {
                        me.open(p, w, cx);
                    }
                }
                Ok(Err(e)) => me.no_chooser(e, cx),
                _ => {}
            });
        })
        .detach();
    }

    pub(crate) fn no_chooser(&mut self, cause: anyhow::Error, cx: &mut Context<Self>) {
        log::error!("no window for choosing a file: {cause:#}");
        self.problem = Some(format!("The window for choosing a file could not be shown. {PORTAL}").into());
        cx.notify();
    }

    /// There is no way to ask for a name, so one is offered. What was written must never be stuck here.
    pub fn no_name_chooser(
        &mut self,
        cause: anyhow::Error,
        named: Named,
        folder: &Path,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        log::error!("no window for choosing a name: {cause:#}");
        let Some(name) = self.session(cx, |s| s.file_name()) else { return };
        let path = free_path(folder, &named.name(&name));
        let text = format!("{PORTAL} Until then, Write can save it as {}.", path.display());
        let answers = vec![("Save There", named.put(path), Weight::Main), ("Cancel", Act::Escape, Weight::Other)];
        let title = "The window for choosing a name could not be shown";
        self.question = Some(Question::new(title, text, answers, w, cx));
        cx.notify();
    }

    /// Whether this window holds nothing that anyone would miss, so that another document can take the
    /// place of what is here.
    fn unused(&self, cx: &App) -> bool {
        let blank = self.session(cx, |s| s.path().is_none() && !s.modified()).unwrap_or(true);
        blank && self.opening.is_none() && self.saving.is_none()
    }

    /// Opens a file here if this window holds nothing yet, and otherwise in a window of its own.
    /// A file that is open already comes to the front.
    pub(crate) fn open(&mut self, file: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let same = |a: &Path| {
            std::fs::canonicalize(a).ok().is_some_and(|a| std::fs::canonicalize(&file).is_ok_and(|b| a == b))
        };
        let here = |s: &Shell, cx: &App| s.session(cx, |s| s.path().is_some_and(same)).unwrap_or(false);
        if here(self, cx) {
            return;
        }
        let me = w.window_handle().window_id();
        for other in cx.windows().into_iter().filter(|o| o.window_id() != me) {
            let Some(other) = other.downcast::<Shell>() else { continue };
            if other.read(cx).is_ok_and(|s| here(s, cx)) {
                let _ = other.update(cx, |_, w, _| w.activate_window());
                return;
            }
        }
        if self.unused(cx) {
            self.start(Some(file), w, cx);
        } else {
            self.another(Some(file), cx);
        }
    }

    pub(crate) fn another(&mut self, file: Option<PathBuf>, cx: &mut Context<Self>) {
        let window = open_window(file, cx);
        cx.spawn(async move |me, cx| {
            if let Err(e) = window.await {
                let _ = me.update(cx, |me, cx| me.no_window(e, cx));
            }
        })
        .detach();
    }

    fn no_window(&mut self, cause: anyhow::Error, cx: &mut Context<Self>) {
        log::error!("no new window: {cause:#}");
        self.problem = Some(format!("A new window could not be opened: {cause}").into());
        cx.notify();
    }

    fn name_window(&self, w: &mut Window, cx: &App) {
        if let Some(name) = self.session(cx, |s| s.name()) {
            w.set_window_title(&format!("{name} - Write"));
        }
    }

    // --- Saving ---------------------------------------------------------------------------------

    /// Saves in a file, or without one in the document's own. A document without a file gets one first.
    pub(crate) fn save(
        &mut self,
        to: Option<PathBuf>,
        force: bool,
        after: After,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.saving.is_some() {
            // A name that was chosen meanwhile is not lost to a plain save, nor is the wish to close.
            self.next = Some(match self.next.take() {
                Some(w) => Request {
                    force: if to.is_some() { force } else { w.force },
                    to: to.or(w.to),
                    after: if w.after == After::Close { w.after } else { after },
                },
                None => Request { to, force, after },
            });
            return;
        }
        let Some(saving) = self.session(cx, |s| s.save(to.clone(), force)) else { return };
        let Some(saving) = saving else { return self.ask_where(Named::Document(after), w, cx) };
        let work = cx.background_spawn(async move { saving.run() });
        self.saving = Some(cx.spawn_in(w, async move |me, cx| {
            let result = work.await;
            let _ = me.update_in(cx, |me, w, cx| me.finish_save(result, to, after, w, cx));
        }));
        cx.notify();
    }

    fn finish_save(
        &mut self,
        result: Result<Saved, Error>,
        to: Option<PathBuf>,
        after: After,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saving = None;
        cx.notify();
        match result {
            Ok(saved) => {
                self.session(cx, |s| s.saved(saved));
                if let Some(p) = self.session(cx, |s| s.path().map(Path::to_path_buf)).flatten() {
                    self.recent.add(&p);
                }
                (self.safe, self.problem) = (true, None);
                self.name_window(w, cx);
                // A copy is noted under the name of its document.
                self.guard(cx);
                self.on_change(cx);
                if let Some(r) = self.next.take() {
                    return self.save(r.to, r.force, r.after, w, cx);
                }
                // Something may have been typed since.
                if after == After::Close && self.may_close(w, cx) {
                    w.remove_window();
                }
            }
            Err(e) => {
                self.next = None;
                log::error!("saving: {}", kind(&e));
                let replaceable = matches!(e, Error::Changed(_) | Error::ReadOnly(_));
                let mut answers =
                    vec![("Save As…", Act::SaveAs(after), Weight::Main), ("Cancel", Act::Escape, Weight::Other)];
                let name = self.session(cx, |s| s.name()).unwrap_or_default();
                let (title, text) = match e {
                    Error::Changed(_) => (
                        format!("“{name}” has changed on disk"),
                        "Another program has saved this file since you opened it. \
                         If you replace it, what that program saved is lost."
                            .to_string(),
                    ),
                    Error::ReadOnly(_) => (
                        format!("“{name}” is protected against changes"),
                        "This file may only be read. Save under another name, or replace it anyway.".to_string(),
                    ),
                    e => ("Your document is not saved".into(), e.to_string()),
                };
                if replaceable {
                    answers.insert(1, ("Replace", Act::SaveOver(to, after), Weight::Other));
                }
                self.question = Some(Question::new(title, text, answers, w, cx));
            }
        }
    }

    /// Lets the user choose a name and a folder, and saves the document or a PDF file there.
    pub(crate) fn ask_where(&mut self, named: Named, w: &mut Window, cx: &mut Context<Self>) {
        let Some((name, folder)) =
            self.session(cx, |s| (s.file_name(), s.path().and_then(Path::parent).map(Path::to_path_buf)))
        else {
            return;
        };
        let folder = folder.unwrap_or_else(documents);
        let answer = cx.prompt_for_new_path(&folder, Some(&named.name(&name)));
        let of = self.desk.as_ref().map(|(d, _)| d.entity_id());
        cx.spawn_in(w, async move |me, cx| {
            let answer = answer.await;
            let _ = me.update_in(cx, |me, w, cx| match answer {
                // The name was for a document that is not here any more.
                _ if me.desk.as_ref().map(|(d, _)| d.entity_id()) != of => {}
                Ok(Ok(Some(chosen))) => {
                    let path = named.file(&chosen);
                    // The window for choosing only asked about the name that was typed.
                    if path != chosen && path.exists() {
                        let title = format!("Replace “{}”?", session_name(&path));
                        let text = "A file with this name is already in that folder.";
                        let (other, again) = named.again();
                        let answers = vec![
                            (other, again, Weight::Main),
                            ("Replace", named.put(path), Weight::Other),
                            ("Cancel", Act::Escape, Weight::Other),
                        ];
                        me.question = Some(Question::new(title, text, answers, w, cx));
                        return cx.notify();
                    }
                    match named {
                        Named::Document(after) => me.save(Some(path), false, after, w, cx),
                        Named::Pdf(wishes) => me.make_pdf(path, wishes, w, cx),
                    }
                }
                Ok(Err(e)) => me.no_name_chooser(e, named, &folder, w, cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Whether the window can close now. If not, the user is asked, or a save or an export has to
    /// finish first.
    pub(crate) fn may_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        // What is asked here is not for Zotero, which could go on with nobody to hear it.
        if self.zotero.is_some() {
            self.leave_zotero(w, cx);
        }
        if self.saving.is_some() {
            self.save(None, false, After::Close, w, cx);
            return false;
        }
        if let Some(e) = &mut self.exporting {
            e.close = true;
            return false;
        }
        let Some((name, true)) = self.session(cx, |s| (s.name(), s.modified())) else {
            self.keeping.give_up();
            return true;
        };
        let answers = vec![
            ("Save", Act::Save(After::Close), Weight::Main),
            ("Don’t Save", Act::Abandon, Weight::Other),
            ("Cancel", Act::Escape, Weight::Other),
        ];
        let title = format!("Save changes to “{name}”?");
        let text = "Your changes will be lost if you don’t save them.";
        self.close_menu(cx);
        self.question = Some(Question::new(title, text, answers, w, cx));
        w.activate_window();
        cx.notify();
        false
    }

    // --- Copies in case Write stops ----------------------------------------------------------------

    /// Prepares the place for a copy of the document.
    fn guard(&mut self, cx: &App) {
        let name = self.session(cx, |s| s.name()).unwrap_or_default();
        self.keeping.give_up();
        let safety = match state_folder(cx) {
            Some(f) => Safety::new(&f.join("recovery"), &name),
            None => Err(std::io::Error::other("there is no home folder")),
        };
        if let Err(e) = &safety {
            self.no_copies(e);
        }
        // Without a place for copies one can still write.
        self.keeping = Keeping { safety: safety.ok().map(Arc::new), ..Default::default() };
    }

    /// Says once that nothing would bring the document back.
    fn no_copies(&mut self, cause: &dyn std::fmt::Display) {
        log::error!("no recovery copy: {cause}");
        if !self.unguarded && self.problem.is_none() {
            self.unguarded = true;
            let text =
                format!("Write cannot keep a copy of what is not saved: {cause}. Save often until this is solved.");
            self.problem = Some(text.into());
        }
    }

    /// The desk has something new to show.
    fn on_change(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        self.follow_caret(cx);
        let Some((now, modified)) = self.session(cx, |s| (s.snapshot().clone(), s.modified())) else { return };
        if !modified {
            if let (Some(safety), Some(_)) = (&self.keeping.safety, self.keeping.kept.take()) {
                safety.clear();
            }
            return;
        }
        self.safe = false;
        let kept = self.keeping.kept.as_ref().is_some_and(|k| Arc::ptr_eq(k, &now));
        if !kept {
            self.keep_soon(cx);
        }
    }

    fn keep_soon(&mut self, cx: &mut Context<Self>) {
        if self.keeping.work.is_some() || self.keeping.safety.is_none() {
            return;
        }
        self.keeping.work = Some(cx.spawn(async move |me, cx| {
            cx.background_executor().timer(KEEP_AFTER).await;
            let _ = me.update(cx, |me, cx| me.keep(cx, None));
        }));
    }

    /// Keeps a copy of the document as it is now, and then lets go of the older one it came from.
    fn keep(&mut self, cx: &mut Context<Self>, from: Option<Lost>) {
        let (Some(safety), Some(draft)) = (self.keeping.safety.clone(), self.session(cx, |s| s.draft())) else {
            return;
        };
        let kept = draft.snapshot().clone();
        let work = cx.background_spawn(async move {
            let done = safety.keep(draft);
            if let (Ok(()), Some(lost)) = (&done, from) {
                let _ = lost.discard();
            }
            (safety, done)
        });
        self.keeping.work = Some(cx.spawn(async move |me, cx| {
            let (safety, done) = work.await;
            let _ = me.update(cx, |me, cx| {
                me.keeping.work = None;
                match done {
                    Ok(()) => (me.keeping.kept, me.unguarded) = (Some(kept.clone()), false),
                    Err(e) => {
                        me.no_copies(&e);
                        cx.notify();
                    }
                }
                // It may have been saved in the meantime, or changed again.
                match me.session(cx, |s| (s.modified(), Arc::ptr_eq(s.snapshot(), &kept))) {
                    Some((true, same)) if !same => me.keep_soon(cx),
                    Some((true, _)) => {}
                    _ => safety.clear(),
                }
            });
        }));
    }

    /// Opens what was left behind.
    pub(crate) fn recover(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_global::<Left>() || cx.global::<Left>().0.is_empty() || self.opening.is_some() {
            return;
        }
        let lost = cx.global_mut::<Left>().0.remove(0);
        if self.unused(cx) {
            self.opening = Some(lost.name.clone().into());
            let from = lost.clone();
            return self.load(w, cx, Some(from), move |fonts| Session::recover(&lost, fonts));
        }
        let window = open_window(None, cx);
        cx.spawn(async move |me, cx| match window.await {
            Ok(window) => {
                let _ = window.update(cx, |s, w, cx| {
                    s.opening = Some(lost.name.clone().into());
                    let from = lost.clone();
                    s.load(w, cx, Some(from), move |fonts| Session::recover(&lost, fonts));
                });
            }
            Err(e) => {
                let _ = me.update(cx, |me, cx| {
                    cx.global_mut::<Left>().0.insert(0, lost);
                    me.no_window(e, cx);
                });
            }
        })
        .detach();
    }

    /// Asks before what was left behind is thrown away, as nothing can bring it back.
    pub(crate) fn ask_to_discard(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = lost(cx).map(|l| l.name.clone()) else { return };
        let title = format!("Discard the unsaved copy of “{name}”?");
        let answers = vec![("Discard Copy", Act::DiscardNow, Weight::Other), ("Keep Copy", Act::Escape, Weight::Main)];
        self.question = Some(Question::new(title, "It can’t be brought back after that.", answers, w, cx));
        cx.notify();
    }

    /// Throws away what was left behind.
    pub(crate) fn discard(&mut self, cx: &mut Context<Self>) {
        if cx.has_global::<Left>() && !cx.global::<Left>().0.is_empty() {
            let _ = cx.global_mut::<Left>().0.remove(0).discard();
        }
        cx.refresh_windows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_ago() {
        let before = |minutes: u64| ago(SystemTime::now() - Duration::from_secs(minutes * 60 + 1));
        assert_eq!(before(0), "a moment ago");
        assert_eq!(before(1), "1 minute ago");
        assert_eq!(before(59), "59 minutes ago");
        assert_eq!(before(130), "2 hours ago");
        assert_eq!(before(3000), "2 days ago");
    }
}
