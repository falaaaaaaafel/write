//! Opening, saving and closing the document of a window, and copies in case Write stops.
use crate::{
    act::{Act, After},
    assets::font_folder,
    desk::Desk,
    finder::Finder,
    nav::Nav,
    popup::{Question, Weight},
    window::{Shell, open_window},
};
use gpui::{App, AppContext, Context, Focusable, Global, PathPromptOptions, Task, Window};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};
use write_doc::{Paper, Snapshot};
use write_layout::fonts::Fonts;
use write_session::{Error, Lost, Safety, Saved, Session, session_name, with_extension};

/// How long after a change a copy is kept.
const KEEP_AFTER: Duration = Duration::from_secs(20);

/// Where Write keeps its own notes, such as the list of recent files. Tests choose another place.
pub struct State(pub PathBuf);

impl Global for State {}

pub(crate) fn state_folder(cx: &App) -> PathBuf {
    if let Some(s) = cx.try_global::<State>() {
        return s.0.clone();
    }
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local/state")));
    base.unwrap_or_else(std::env::temp_dir).join("write-app")
}

pub(crate) fn paper() -> Paper {
    let locale = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty()));
    Paper::for_locale(&locale.unwrap_or_default())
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

impl Shell {
    pub(crate) fn session<T>(&self, cx: &App, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
        self.desk.as_ref().map(|(d, _)| f(&mut d.read(cx).session().borrow_mut()))
    }

    // --- Opening --------------------------------------------------------------------------------

    /// Opens a file in this window, or an empty document. Reading and laying out happen in the background.
    pub(crate) fn start(&mut self, file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_global::<Left>() {
            let left = Safety::lost(&state_folder(cx).join("recovery"));
            cx.set_global(Left(left));
        }
        self.opening = file.as_deref().map(|f| session_name(f).into());
        self.load(window, cx, None, move |fonts| match file {
            Some(f) => Session::open(&f, fonts),
            None => Ok(Session::blank(paper(), fonts)),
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
        if self.desk.is_none() {
            window.focus(&self.focus, cx);
        }
        let work = cx.background_spawn(async move { f(Fonts::new(&font_folder(), true)) });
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
                let desk = cx.new(|cx| Desk::new(session, w, cx));
                let nav = cx.new(|cx| Nav::new(desk.clone(), cx));
                self.home.offer_fonts(&desk, cx);
                self.finder = Some(cx.new(|cx| Finder::new(desk.clone(), w, cx)));
                w.focus(&desk.focus_handle(cx), cx);
                self.watch = vec![
                    cx.observe_in(&desk, w, |me, _, w, cx| me.on_change(w, cx)),
                    cx.subscribe_in(&desk, w, Self::on_desk),
                ];
                (self.desk, self.safe) = (Some((desk, nav)), false);
                self.follow_caret(cx);
                self.guard(cx);
                if let Some(lost) = from {
                    // There must be a new copy before the old one goes.
                    self.keep(cx, Some(lost));
                }
                self.name_window(w, cx);
            }
            Err(e) => {
                self.problem = Some(e.to_string().into());
                // There is always a document to work with.
                if self.desk.is_none() {
                    let problem = self.problem.take();
                    self.start(None, w, cx);
                    self.problem = problem;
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
                Ok(Err(_)) => me.no_chooser(cx),
                _ => {}
            });
        })
        .detach();
    }

    pub(crate) fn no_chooser(&mut self, cx: &mut Context<Self>) {
        self.problem = Some(
            "The window for choosing a file could not be shown. This needs a desktop portal, \
             such as xdg-desktop-portal-kde or xdg-desktop-portal-gtk."
                .into(),
        );
        cx.notify();
    }

    /// Whether this window holds nothing that anyone would miss.
    fn unused(&self, cx: &App) -> bool {
        self.session(cx, |s| s.path().is_none() && !s.modified()).unwrap_or(true)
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
                let _ = me.update(cx, |me, cx| {
                    me.problem = Some(format!("A new window could not be opened: {e}").into());
                    cx.notify();
                });
            }
        })
        .detach();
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
            self.next = Some(Request { to, force, after });
            return;
        }
        let Some(saving) = self.session(cx, |s| s.save(to.clone(), force)) else { return };
        let Some(saving) = saving else { return self.ask_where(after, w, cx) };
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
                self.on_change(w, cx);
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
                let changed = matches!(e, Error::Changed(_));
                let mut answers =
                    vec![("Save As…", Act::SaveAs(after), Weight::Main), ("Cancel", Act::Escape, Weight::Other)];
                let (title, text) = if changed {
                    answers.insert(1, ("Replace", Act::SaveOver(to, after), Weight::Other));
                    let name = self.session(cx, |s| s.name()).unwrap_or_default();
                    let text = "Another program has saved this file since you opened it. \
                                If you replace it, what that program saved is lost.";
                    (format!("“{name}” has changed on disk"), text.to_string())
                } else {
                    ("Your document is not saved".into(), e.to_string())
                };
                self.question = Some(Question::new(title, text, answers, w, cx));
            }
        }
    }

    /// Lets the user choose a name and a folder, and saves there.
    pub(crate) fn ask_where(&mut self, after: After, w: &mut Window, cx: &mut Context<Self>) {
        let Some((name, folder)) =
            self.session(cx, |s| (s.file_name(), s.path().and_then(Path::parent).map(Path::to_path_buf)))
        else {
            return;
        };
        let answer = cx.prompt_for_new_path(&folder.unwrap_or_else(documents), Some(&name));
        cx.spawn_in(w, async move |me, cx| {
            let answer = answer.await;
            let _ = me.update_in(cx, |me, w, cx| match answer {
                Ok(Ok(Some(chosen))) => {
                    let path = with_extension(chosen.clone());
                    // The window for choosing only asked about the name that was typed.
                    if path != chosen && path.exists() {
                        let title = format!("Replace “{}”?", session_name(&path));
                        let text = "A file with this name is already in that folder.";
                        let answers = vec![
                            ("Save As…", Act::SaveAs(after), Weight::Main),
                            ("Replace", Act::SaveOver(Some(path), after), Weight::Other),
                            ("Cancel", Act::Escape, Weight::Other),
                        ];
                        me.question = Some(Question::new(title, text, answers, w, cx));
                        return cx.notify();
                    }
                    me.save(Some(path), false, after, w, cx);
                }
                Ok(Err(_)) => me.no_chooser(cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Whether the window can close now. If not, the user is asked or a save has to finish first.
    pub(crate) fn may_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.saving.is_some() {
            self.next = Some(Request { to: None, force: false, after: After::Close });
            return false;
        }
        let Some((name, true)) = self.session(cx, |s| (s.name(), s.modified())) else { return true };
        let answers = vec![
            ("Save", Act::Save(After::Close), Weight::Main),
            ("Don’t Save", Act::Abandon, Weight::Other),
            ("Cancel", Act::Escape, Weight::Other),
        ];
        let title = format!("Save changes to “{name}”?");
        let text = "Your changes will be lost if you don’t save them.";
        self.menu = None;
        self.question = Some(Question::new(title, text, answers, w, cx));
        w.activate_window();
        cx.notify();
        false
    }

    // --- Copies in case Write stops ----------------------------------------------------------------

    /// Prepares the place for a copy of the document.
    fn guard(&mut self, cx: &App) {
        let name = self.session(cx, |s| s.name()).unwrap_or_default();
        let safety = Safety::new(&state_folder(cx).join("recovery"), &name);
        // Without a place for copies one can still write.
        self.keeping = Keeping { safety: safety.ok().map(Arc::new), ..Default::default() };
    }

    /// The desk has something new to show.
    fn on_change(&mut self, w: &mut Window, cx: &mut Context<Self>) {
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
        if kept || self.keeping.work.is_some() {
            return;
        }
        self.keeping.work = Some(cx.spawn_in(w, async move |me, cx| {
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
                    Ok(()) => me.keeping.kept = Some(kept),
                    Err(e) => eprintln!("{e}"),
                }
                // It may have been saved in the meantime, or changed again.
                match me.session(cx, |s| s.modified()) {
                    Some(true) => cx.notify(),
                    _ => safety.clear(),
                }
            });
        }));
    }

    /// Opens what was left behind.
    pub(crate) fn recover(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_global::<Left>() || cx.global::<Left>().0.is_empty() {
            return;
        }
        let lost = cx.global_mut::<Left>().0.remove(0);
        if self.unused(cx) {
            self.opening = Some(lost.name.clone().into());
            let from = lost.clone();
            return self.load(w, cx, Some(from), move |fonts| Session::recover(&lost, fonts));
        }
        let window = open_window(None, cx);
        cx.spawn(async move |_, cx| {
            if let Ok(window) = window.await {
                let _ = window.update(cx, |s, w, cx| {
                    s.opening = Some(lost.name.clone().into());
                    let from = lost.clone();
                    s.load(w, cx, Some(from), move |fonts| Session::recover(&lost, fonts));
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
