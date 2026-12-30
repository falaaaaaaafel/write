//! The window: title bar, ribbon, pages, desk and status bar.
use crate::{
    act::{Act, After, Do, Named},
    amount::Measure,
    authorities_form::AuthoritiesForm,
    bookmark_form::BookmarkForm,
    border_form::BorderForm,
    caption_form::CaptionForm,
    case_form::CaseForm,
    choices::{self, Chosen, choose, settings},
    cite_form::CiteForm,
    cite_style_form::CiteStyleForm,
    column_form::ColumnForm,
    contents_form::ContentsForm,
    desk::{Desk, Event, Stay},
    dialog::{Closed, Dialog, StartForm},
    edit_source_form::EditSourceForm,
    entry_form::EntryForm,
    export::{ExportForm, Exported, Exporting},
    files::{Keeping, Request, ago, lost, paper, state_folder},
    finder::Finder,
    font_form::FontForm,
    home::{Home, style_name},
    index_form::IndexForm,
    keytips::{Controls, Does, KeyTips, Part, listing, part, tab_key},
    kit::{
        FONT, Hushed, Strip, bare, icon, island, place_of_focus, press, segments, strong, tile, tiny, tipped,
        zoom_slider,
    },
    language_form::LanguageForm,
    level_form::LevelForm,
    link_form::LinkForm,
    mark_form::MarkForm,
    marking::Told,
    motion::{From, GROUND, appear, dim, ease_out},
    nav::{self, Nav},
    note_form::NoteForm,
    page_border_form::PageBorderForm,
    page_form::{NumberForm, PageForm},
    pages::Boxes,
    picture_tab::{AltForm, picture_menu},
    popup::{Item, Menu, Question, Turn},
    reference_form::ReferenceForm,
    references::reference_menu,
    rulers::{ROOM, Rulers},
    size::{self, px},
    sort_form::SortForm,
    source_form::SourceForm,
    spelling::mistake_menu,
    spelling_panel::SpellingPanel,
    spread::{LEAST, MOST},
    table_tab::{CountForm, Making, table_menu},
    theme::{between, ground, theme},
    transliteration,
    verse_form::VerseForm,
    words_form::WordsForm,
    zotero::Talking,
};
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Bounds, Context, CursorStyle, Decorations, Div, Entity,
    FocusHandle, Focusable, HitboxBehavior, Hsla, ModifiersChangedEvent, MouseButton, Pixels, Point, Render,
    ResizeEdge, Role, SharedString, Size, Stateful, Subscription, Task, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowHandle, WindowOptions, canvas, div, point, prelude::*, size,
};
use std::path::PathBuf;
use write_doc::{NoteKind, table::TableChange};
use write_session::{Session, recent::Recent};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    File,
    Home,
    Insert,
    Layout,
    References,
    Review,
    View,
    /// Headers and footers. It is there while one is being written.
    Margin,
    /// The same for a table while the caret is in it: how it looks, and what it is made of.
    TableDesign,
    TableLayout,
    /// And for a picture, while one is selected.
    Picture,
}

impl Tab {
    /// Whether it is there only while what it is about is being worked on.
    fn comes_and_goes(self) -> bool {
        matches!(self, Tab::Margin | Tab::TableDesign | Tab::TableLayout | Tab::Picture)
    }
}

pub(crate) const TABS: [(Tab, &str); 11] = [
    (Tab::File, "File"),
    (Tab::Home, "Home"),
    (Tab::Insert, "Insert"),
    (Tab::Layout, "Layout"),
    (Tab::References, "References"),
    (Tab::Review, "Review"),
    (Tab::View, "View"),
    (Tab::Margin, "Header & Footer"),
    (Tab::TableDesign, "Table Design"),
    (Tab::TableLayout, "Table Layout"),
    (Tab::Picture, "Picture Format"),
];

pub struct Shell {
    pub(crate) focus: FocusHandle,
    pub(crate) tab: Tab,
    pub(crate) tabs: [FocusHandle; TABS.len()],
    /// The last of the tabs that are always there, to go back to when another one goes.
    back: Tab,
    /// Whether a header is being written, whether the caret is in a table, and whether a picture is
    /// selected.
    in_margin: bool,
    in_table: bool,
    on_picture: bool,
    pub(crate) show_nav: bool,
    /// The width of the pane before the mouse took hold of its edge.
    pub(crate) pulled: Option<Option<u16>>,
    pub(crate) show_structure: bool,
    /// The ribbon and the row of its tabs, which may be wider than the window.
    pub(crate) strip: Strip,
    tab_strip: Strip,
    pub(crate) desk: Option<(Entity<Desk>, Entity<Nav>)>,
    /// The desk with rulers around it.
    pub(crate) rulers: Option<Entity<Rulers>>,
    /// The name of the file that is being opened.
    pub(crate) opening: Option<SharedString>,
    pub(crate) work: Option<Task<()>>,
    pub(crate) problem: Option<SharedString>,
    pub(crate) told: Option<Told>,
    pub(crate) question: Option<Question>,
    pub(crate) menu: Option<Menu>,
    pub(crate) tips: Option<KeyTips>,
    /// Whether Alt went down, and nothing else was done since.
    alt: bool,
    dialog: Option<(Entity<Dialog>, Subscription, Stay)>,
    /// The colours that the ground of the window had and has, and how often it changed.
    section: (usize, usize, usize),
    pub(crate) home: Home,
    pub(crate) boxes: Boxes,
    pub(crate) finder: Option<Entity<Finder>>,
    pub(crate) spelling: Option<Entity<SpellingPanel>>,
    /// Whether the panel with letters for Arabic words shows, and its focus.
    pub(crate) letters: bool,
    on_letters: FocusHandle,
    /// Set while Zotero works on the document.
    pub(crate) zotero: Option<Talking>,
    /// The save that is under way, and the one that waits for it.
    pub(crate) saving: Option<Task<()>>,
    pub(crate) next: Option<Request>,
    /// The PDF file that is being made, and the one that was made last.
    pub(crate) exporting: Option<Exporting>,
    pub(crate) exported: Option<Exported>,
    /// Set for a moment after everything was saved.
    pub(crate) safe: bool,
    pub(crate) keeping: Keeping,
    /// Whether the user was told that no copies can be kept.
    pub(crate) unguarded: bool,
    pub(crate) recent: Recent,
    pub(crate) watch: Vec<Subscription>,
}

/// Opens a window with a file or, without one, an empty document.
pub fn open_window(file: Option<PathBuf>, cx: &mut App) -> Task<gpui::Result<WindowHandle<Shell>>> {
    let bounds = Bounds::centered(None, size(gpui::px(1440.0), gpui::px(900.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Write".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        window_min_size: Some(size(gpui::px(size::LEAST.0), gpui::px(size::LEAST.1))),
        app_id: Some("write-app".into()),
        ..Default::default()
    };
    choices::load(cx);
    cx.open_window(options, |w, cx| {
        let shell = cx.new(|cx| Shell::new(w, cx));
        shell.update(cx, |s, cx| s.start(file, w, cx));
        let weak = shell.downgrade();
        w.on_window_should_close(cx, move |w, cx| weak.update(cx, |s, cx| s.may_close(w, cx)).unwrap_or(true));
        shell
    })
}

impl Shell {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        // Whatever Alt leads to in another window, this one has nothing to do with it.
        cx.observe_window_activation(w, |me, w, cx| {
            if !w.is_window_active() {
                (me.alt, me.tips) = (false, None);
                cx.notify();
            }
        })
        .detach();
        // What is chosen in one window holds for all.
        cx.observe_global_in::<Chosen>(w, |me, _, cx| me.heed(cx)).detach();
        cx.observe_window_appearance(w, |_, w, cx| choices::follow(w.appearance(), cx)).detach();
        let id = w.window_handle().window_id();
        cx.on_release(move |_, cx| Controls::forget(id, cx)).detach();
        Shell {
            home: Home::new(w, cx),
            boxes: Boxes::new(w, cx),
            finder: None,
            spelling: None,
            letters: false,
            on_letters: cx.focus_handle(),
            focus: cx.focus_handle(),
            tab: Tab::Home,
            tabs: [(); TABS.len()].map(|()| cx.focus_handle()),
            back: Tab::Home,
            in_margin: false,
            in_table: false,
            on_picture: false,
            show_nav: true,
            pulled: None,
            show_structure: false,
            strip: Strip::default(),
            tab_strip: Strip::default(),
            desk: None,
            rulers: None,
            opening: None,
            work: None,
            problem: None,
            told: None,
            question: None,
            menu: None,
            tips: None,
            alt: false,
            dialog: None,
            zotero: None,
            section: (0, 0, 0),
            saving: None,
            next: None,
            exporting: None,
            exported: None,
            safe: false,
            keeping: Keeping::default(),
            unguarded: false,
            recent: Recent::load(state_folder(cx).as_deref()),
            watch: vec![],
        }
    }

    /// Does what the user chose for all windows.
    fn heed(&mut self, cx: &mut Context<Self>) {
        self.desk.iter().for_each(|d| d.0.update(cx, Desk::heed));
        cx.notify();
    }

    /// The desk, for tests.
    pub fn desk(&self) -> Option<&Entity<Desk>> {
        self.desk.as_ref().map(|d| &d.0)
    }

    /// The tab that is open.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub(crate) fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::File {
            self.recent.refresh();
        }
        cx.notify();
    }

    /// Whether something lies over the window that has to go first.
    pub(crate) fn covered(&self) -> bool {
        self.question.is_some() || self.dialog.is_some() || self.menu.is_some() || self.zotero.is_some()
    }

    /// What went wrong last, as shown to the user.
    pub fn problem(&self) -> Option<&SharedString> {
        self.problem.as_ref()
    }

    pub fn has_menu(&self) -> bool {
        self.menu.is_some()
    }

    /// The question that waits for an answer.
    pub fn question(&self) -> Option<&SharedString> {
        self.question.as_ref().map(|q| &q.title)
    }

    pub(crate) fn run(&mut self, Do(act): &Do, w: &mut Window, cx: &mut Context<Self>) {
        // While something lies over the window, only what it offers can be done.
        let turn = match act {
            Act::FocusNext => Some(Turn::Next),
            Act::FocusPrevious => Some(Turn::Previous),
            Act::FocusRow(down) => Some(if *down { Turn::Down } else { Turn::Up }),
            _ => None,
        };
        if let Some(turn) = turn {
            if let Some(q) = &self.question {
                q.ring.step(turn, w, cx);
                return;
            }
            if let Some(m) = &self.menu {
                return m.step(turn, w, cx);
            }
        }
        // The document waits until Zotero is through.
        if self.zotero.is_some() {
            // It waits for an answer to what it asked, so nothing else takes the question away.
            let asked = self.question.is_some();
            match act {
                Act::TellZotero(answer) if asked => self.tell_zotero(*answer, w, cx),
                // To close a question of Zotero is to say no, or that it was read.
                Act::Escape if asked => self.tell_zotero(0, w, cx),
                Act::Escape | Act::LeaveZotero => self.leave_zotero(w, cx),
                _ => {}
            }
            return;
        }
        let asked = self.question.is_some();
        if let Some(q) = &self.question {
            if *act != Act::Escape && !q.answers.iter().any(|a| a.1 == *act) {
                return;
            }
            self.question = None;
            // What was answered is about the document, so a dialog that is still open gives way.
            if *act != Act::Escape {
                self.dialog = None;
            }
        }
        // A dialog has buttons of its own. Of the keys only those that lead through it are for it.
        if let Some((d, ..)) = &self.dialog {
            match act {
                Act::FocusNext => Dialog::step(d, false, w, cx),
                Act::FocusPrevious => Dialog::step(d, true, w, cx),
                Act::Escape if !asked => {
                    let back = d.read(cx).back(cx);
                    self.dialog = None;
                    self.leave(w, cx);
                    if let Some(act) = back {
                        return self.run(&Do(act), w, cx);
                    }
                }
                _ => {}
            }
            return cx.notify();
        }
        // While another document is on its way here, there is nothing to work on.
        let ways_out = matches!(act, Act::New | Act::Open | Act::OpenFile(_) | Act::Close | Act::Abandon);
        if self.opening.is_some() && !ways_out {
            return;
        }
        let alt = std::mem::take(&mut self.alt);
        if *act == Act::KeyTips(true) && !alt {
            return;
        }
        // A chapter that is held stays where it was, and so does the edge of the pane.
        if *act == Act::Escape && cx.stop_active_drag(w) {
            if let Some(pane) = self.pulled.take() {
                choose(cx, |s| s.pane = pane);
            }
            return;
        }
        let tips = self.tips.take();
        if let Some(t) = tips.as_ref().filter(|_| *act == Act::Escape) {
            // Back to the tabs from what is on one of them, and out from there.
            return if t.deep() { self.show_tips(w, cx) } else { self.leave(w, cx) };
        }
        let menu = self.close_menu(cx);
        let open = menu.as_ref().and_then(|m| m.of);
        self.remember(act);
        if *act == Act::Escape {
            self.forget_boxes(cx);
            if self.rulers.as_ref().is_some_and(|r| r.update(cx, Rulers::cancel)) {
                return;
            }
        }
        let finding = self.finder.as_ref().is_some_and(|f| f.read(cx).shown());
        let checking = self.spelling.as_ref().is_some_and(|p| p.read(cx).shown());
        if let (Act::Spelling | Act::NextMistake, Some((d, _))) = (act, &self.desk) {
            d.update(cx, Desk::read_now);
        }
        // The next mistake opens a menu, or the panel that says that there is none.
        let spells = *act == Act::Spelling
            || *act == Act::NextMistake && self.session(cx, |s| s.mistakes().is_empty()) == Some(true);
        // Each of the panels takes the place of the others.
        let had_letters = std::mem::take(&mut self.letters);
        self.letters = match act {
            Act::Transliteration => !had_letters,
            Act::Find | Act::Replace | Act::CloseTransliteration => false,
            Act::Escape => had_letters && (menu.is_some() || asked),
            _ => had_letters && !spells,
        };
        if self.letters && !had_letters {
            self.finder.iter().filter(|_| finding).for_each(|f| f.update(cx, |f, cx| f.close(cx)));
            self.spelling.iter().filter(|_| checking).for_each(|p| p.update(cx, |p, cx| p.close(cx)));
        }
        if let Some(p) = self.spelling.clone() {
            if spells {
                self.finder.iter().filter(|_| finding).for_each(|f| f.update(cx, |f, cx| f.close(cx)));
                p.update(cx, |p, cx| p.open(w, cx));
                return cx.notify();
            }
            let closes = matches!(act, Act::CloseSpelling | Act::Find | Act::Replace);
            if checking && (closes || *act == Act::Escape && menu.is_none() && !asked) {
                p.update(cx, |p, cx| p.close(cx));
            }
        }
        if let Some(f) = self.finder.clone() {
            let done = f.update(cx, |f, cx| {
                match act {
                    Act::Find => f.open(false, w, cx),
                    Act::Replace => f.open(true, w, cx),
                    Act::FindNext(back) => f.next(*back, cx),
                    Act::ReplaceNext => f.replace(cx),
                    Act::ReplaceAll => f.replace_all(cx),
                    _ => return false,
                }
                true
            });
            // The caret stays in the panel, or in the text when the key was pressed there.
            if done {
                return cx.notify();
            }
            if *act == Act::CloseFind || (finding && *act == Act::Escape && menu.is_none() && !asked) {
                f.update(cx, |f, cx| f.close(cx));
            }
        }
        match act {
            Act::Drop(of) if open != Some(*of) => self.unfold(*of, w, cx),
            Act::FocusNext => {
                w.focus_next(cx);
                return self.follow_focus(w, cx);
            }
            Act::FocusPrevious => {
                w.focus_prev(cx);
                return self.follow_focus(w, cx);
            }
            Act::Along(on) => {
                let was = w.focused(cx);
                if *on {
                    w.focus_next(cx)
                } else {
                    w.focus_prev(cx)
                };
                let inside = w.context_stack().iter().any(|c| c.contains("Ribbon"));
                if let Some(f) = was.filter(|_| !inside) {
                    f.focus(w, cx);
                }
                return self.follow_focus(w, cx);
            }
            Act::KeyTips(_) if tips.is_none() => return self.show_tips(w, cx),
            Act::TabBeside(on) => return self.tab_beside(*on, w, cx),
            Act::ToTab => return self.tabs[self.tab as usize].focus(w, cx),
            Act::FocusPart => return self.next_part(w, cx),
            Act::New => self.another(None, cx),
            Act::Open => self.ask_for_file(w, cx),
            Act::OpenFile(f) => self.open(f.clone(), w, cx),
            Act::Save(after) => self.save(None, false, *after, w, cx),
            Act::SaveAs(after) => self.ask_where(Named::Document(*after), w, cx),
            Act::SaveOver(to, after) => self.save(to.clone(), true, *after, w, cx),
            Act::Export => self.ask(act, w, cx),
            Act::ExportAs(wishes) => self.ask_where(Named::Pdf(wishes.clone()), w, cx),
            Act::ExportTo(to, wishes) => self.make_pdf(to.clone(), wishes.clone(), w, cx),
            Act::Show(file) => cx.open_with_system(file),
            Act::Close => {
                if self.may_close(w, cx) {
                    return w.remove_window();
                }
                return cx.notify();
            }
            Act::Abandon => {
                self.keeping.give_up();
                return w.remove_window();
            }
            Act::Recover => self.recover(w, cx),
            Act::Discard => self.ask_to_discard(w, cx),
            Act::DiscardNow => self.discard(cx),
            Act::ToggleNav => self.show_nav = !self.show_nav,
            Act::Headings(on) => choose(cx, |s| s.headings = *on),
            Act::ShowLevels(count) => self.desk.iter().for_each(|d| {
                let outline = d.1.read(cx).outline().clone();
                outline.update(cx, |o, cx| o.show_levels(*count, cx));
            }),
            Act::HeadingMenu(n) => self.heading_menu(*n, w, cx),
            Act::Structure => {
                self.show_structure = !self.show_structure;
                let on = self.show_structure;
                self.desk.iter().for_each(|d| d.0.update(cx, |d, cx| d.show_structure(on, cx)));
            }
            Act::Signs => choose(cx, |s| s.signs = !s.signs),
            Act::Rulers => choose(cx, |s| s.rulers = !s.rulers),
            Act::Appearance(to) => choose(cx, |s| s.appearance = *to),
            Act::Resize(to) => choose(cx, |s| s.size = *to),
            Act::DarkPage => choose(cx, |s| s.dark_page = !s.dark_page),
            Act::NextTabKind => self.rulers.iter().for_each(|r| r.update(cx, Rulers::next_kind)),
            Act::StyleMenu(name) => self.style_menu(name, w, cx),
            Act::TabStops | Act::Font | Act::Paragraph | Act::NumberValue | Act::NewStyle | Act::ModifyStyle(_) => {
                self.ask(act, w, cx)
            }
            Act::Frame | Act::Sort | Act::ChapterLevels | Act::ListLevels => self.ask(act, w, cx),
            Act::PageSetup(_) | Act::PageNumbers | Act::MoreColumns | Act::PageBorders => self.ask(act, w, cx),
            Act::AltText | Act::TableSize | Act::SplitCells => self.ask(act, w, cx),
            Act::MoreContents | Act::Figures | Act::ChangeContents => self.ask(act, w, cx),
            Act::Link | Act::Bookmark | Act::CrossReference | Act::Verse => self.ask(act, w, cx),
            Act::Language | Act::Dictionary => self.ask(act, w, cx),
            Act::MarkMistakes(marks) => self.mark_mistakes(*marks, cx),
            Act::MarkEntry(at) | Act::MarkCitation(at) if at.is_some() || self.may_mark(cx) => self.ask(act, w, cx),
            Act::Mark(entry, everywhere) => self.mark(entry, everywhere.as_deref(), w, cx),
            Act::MarkFromFile => self.mark_from_file(w, cx),
            Act::Index | Act::Authorities => self.ask(act, w, cx),
            Act::OwnMark if self.session(cx, |s| s.can_note()) == Some(true) => self.ask(act, w, cx),
            Act::NoteOptions | Act::Sources(..) | Act::EditSource(..) | Act::CiteStyle => self.ask(act, w, cx),
            Act::Zotero(errand) => self.ask_zotero(*errand, w, cx),
            Act::Cite(_) if self.session(cx, |s| s.can_cite() || s.is_at_citation()) == Some(true) => {
                self.ask(act, w, cx)
            }
            // In headers and notes there is nothing that a caption could be for.
            Act::Caption if self.session(cx, |s| s.captioned().is_some()) == Some(true) => self.ask(act, w, cx),
            Act::SectionMenu(first, last) => self.section_menu(*first..=*last, w, cx),
            Act::JoinSections(first) if self.keeps_which(*first, w, cx) => {}
            // What takes the end of a section away may change how many pages look.
            Act::Erase(motion) if self.erases_break(*motion, w, cx) => {}
            Act::Cut if self.cuts_break(w, cx) => {}
            Act::LinkMargin(true) if self.drops_margin(w, cx) => {}
            Act::InsertPicture => self.ask_for_pictures(false, w, cx),
            Act::ChangePicture => self.ask_for_pictures(true, w, cx),
            // It has closed something else.
            Act::Escape if menu.is_some() || asked || finding || checking || had_letters => {}
            _ => {
                if let Some((d, _)) = &self.desk {
                    d.update(cx, |d, cx| d.run(act, cx));
                }
            }
        }
        // The text has the caret again, whatever was pressed.
        if !self.covered() {
            self.leave(w, cx);
        }
        cx.notify();
    }

    fn show_tips(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.tabs[self.tab as usize].focus(w, cx);
        self.tips = Some(KeyTips::on_tabs());
        cx.notify();
    }

    fn tab_beside(&mut self, on: bool, w: &mut Window, cx: &mut Context<Self>) {
        let there: Vec<_> = TABS.into_iter().map(|t| t.0).filter(|t| self.offers(*t)).collect();
        let now = there.iter().position(|t| *t == self.tab).unwrap_or(0);
        let next = if on { (now + 1).min(there.len() - 1) } else { now.saturating_sub(1) };
        self.show_tab(there[next], cx);
        self.tabs[there[next] as usize].focus(w, cx);
    }

    /// Leads the focus from one part of the window to the next.
    fn next_part(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let parts = self.desk.as_ref().map(|(d, n)| (d.focus_handle(cx), n.focus_handle(cx)));
        let among_letters = self.on_letters.contains_focused(w, cx);
        match parts {
            Some((desk, _)) if desk.contains_focused(w, cx) => self.tabs[self.tab as usize].focus(w, cx),
            Some((_, nav)) if self.show_nav && !among_letters && !nav.contains_focused(w, cx) => nav.focus(w, cx),
            Some(_) if self.letters && !among_letters => self.on_letters.focus(w, cx),
            _ => self.leave(w, cx),
        }
    }

    /// Scrolls the ribbon to the control that has the focus.
    pub(crate) fn follow_focus(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = place_of_focus(w, cx) else { return };
        let view = self.strip.at.bounds();
        if view.top() <= at.top() && at.bottom() <= view.bottom() {
            self.strip.bring(at);
            cx.notify();
        }
    }

    /// Opens the dialog for this.
    fn ask(&mut self, act: &Act, w: &mut Window, cx: &mut Context<Self>) {
        let Some((desk, _)) = self.desk.clone() else { return };
        let stay = desk.update(cx, |d, cx| d.stay(cx));
        let measure = Measure::with(paper(cx));
        let session = desk.read(cx).session().clone();
        let there = (*act == Act::Sort).then(|| session.borrow().sortable('\t')).transpose();
        let there = match there {
            Ok(there) => there,
            Err(e) => return self.problem = Some(e.to_string().into()),
        };
        let pen = self.home.pen.clone();
        let dialog = cx.new(|cx| match act {
            Act::Export => {
                let (current, count) = session.borrow().on_paper(desk.read(cx).current());
                let form = cx.new(|cx| ExportForm::new(current, count, w, cx));
                Dialog::of("Export PDF", form, 0, desk, w, cx)
            }
            Act::Font => {
                let form = cx.new(|cx| FontForm::new(desk.clone(), w, cx));
                Dialog::of("Font", form, 0, desk, w, cx)
            }
            Act::Frame => {
                let form = cx.new(|cx| BorderForm::new(desk.clone(), &pen, w, cx));
                Dialog::of("Borders and Shading", form, 0, desk, w, cx)
            }
            Act::Sort => {
                let form = cx.new(|cx| SortForm::new(desk.clone(), there.unwrap_or_default(), w, cx));
                Dialog::of("Sort", form, 0, desk, w, cx)
            }
            Act::ChapterLevels | Act::ListLevels => {
                let of = act == &Act::ChapterLevels;
                let levels = if of { session.borrow().chapter_levels() } else { session.borrow().list_levels() };
                let form = cx.new(|cx| LevelForm::new(desk.clone(), levels, measure, w, cx));
                Dialog::of(if of { "Chapter Numbers" } else { "Multilevel List" }, form, 0, desk, w, cx)
            }
            Act::MoreContents | Act::Figures | Act::ChangeContents => {
                let title = match act {
                    Act::MoreContents => "Table of Contents",
                    Act::Figures => "Table of Figures",
                    _ => "Change Table",
                };
                let form = cx.new(|cx| ContentsForm::new(desk.clone(), *act == Act::Figures, w, cx));
                Dialog::of(title, form, 0, desk, w, cx)
            }
            Act::MarkEntry(at) => {
                let form = cx.new(|cx| EntryForm::new(desk.clone(), *at, w, cx));
                Dialog::of(if at.is_some() { "Edit Mark" } else { "Mark Entry" }, form, 0, desk, w, cx)
            }
            Act::MarkCitation(at) => {
                let form = cx.new(|cx| CaseForm::new(desk.clone(), *at, w, cx));
                Dialog::of(if at.is_some() { "Edit Mark" } else { "Mark Citation" }, form, 0, desk, w, cx)
            }
            Act::Index => {
                let title = if session.borrow().index().is_some() { "Change Index" } else { "Insert Index" };
                let form = cx.new(|cx| IndexForm::new(desk.clone(), cx));
                Dialog::of(title, form, 0, desk, w, cx)
            }
            Act::Authorities => {
                let there = session.borrow().authorities().is_some();
                let form = cx.new(|cx| AuthoritiesForm::new(desk.clone(), w, cx));
                Dialog::of(if there { "Change Table" } else { "Table of Authorities" }, form, 0, desk, w, cx)
            }
            Act::Link => {
                let form = cx.new(|cx| LinkForm::new(desk.clone(), w, cx));
                let title = if session.borrow().link_here().is_some() { "Edit Link" } else { "Insert Link" };
                Dialog::of(title, form, 0, desk, w, cx)
            }
            Act::Caption => {
                let form = cx.new(|cx| CaptionForm::new(desk.clone(), w, cx));
                Dialog::of("Insert Caption", form, 0, desk, w, cx)
            }
            Act::CrossReference => {
                let form = cx.new(|cx| ReferenceForm::new(desk.clone(), w, cx));
                Dialog::of("Cross-reference", form, 0, desk, w, cx)
            }
            Act::OwnMark => {
                let form = cx.new(|cx| MarkForm::new(w, cx));
                Dialog::of("Note with Own Mark", form, 0, desk, w, cx)
            }
            Act::NoteOptions => {
                let kind = session.borrow().note_here().map_or(NoteKind::Foot, |n| n.kind);
                let form = cx.new(|cx| NoteForm::new(&session.borrow(), w, cx));
                Dialog::of("Footnotes and Endnotes", form, usize::from(kind == NoteKind::End), desk, w, cx)
            }
            Act::Cite(begun) => {
                let form = cx.new(|cx| CiteForm::new(desk.clone(), begun.clone(), w, cx));
                let title = if session.borrow().is_at_citation() { "Edit Citation" } else { "Insert Citation" };
                Dialog::of(title, form, 0, desk, w, cx)
            }
            Act::Sources(on, cites) => {
                let form = cx.new(|cx| SourceForm::new(desk.clone(), on.as_deref(), cites.clone(), w, cx));
                Dialog::of("Sources", form, 0, desk, w, cx)
            }
            Act::EditSource(key, cites) => {
                let form = cx.new(|cx| EditSourceForm::new(desk.clone(), key.as_deref(), cites.clone(), w, cx));
                Dialog::of(if key.is_some() { "Edit Source" } else { "New Source" }, form, 0, desk, w, cx)
            }
            Act::CiteStyle => {
                let form = cx.new(|cx| CiteStyleForm::new(desk.clone(), w, cx));
                Dialog::of("Citation Style", form, 0, desk, w, cx)
            }
            Act::Verse => {
                let form = cx.new(|cx| VerseForm::new(desk.clone(), w, cx));
                Dialog::of("Insert Qur’an Verse", form, 0, desk, w, cx)
            }
            Act::Bookmark => {
                let form = cx.new(|cx| BookmarkForm::new(desk.clone(), w, cx));
                Dialog::of("Bookmarks", form, 0, desk, w, cx)
            }
            Act::Language => {
                let form = cx.new(|cx| LanguageForm::new(&desk, cx));
                Dialog::of("Language", form, 0, desk, w, cx)
            }
            Act::Dictionary => {
                let form = cx.new(|cx| WordsForm::new(desk.clone(), w, cx));
                Dialog::of("Dictionary", form, 0, desk, w, cx)
            }
            Act::NumberValue => {
                let form = cx.new(|cx| StartForm::new(w, cx));
                Dialog::of("Set Numbering Value", form, 0, desk, w, cx)
            }
            Act::PageSetup(tab) => {
                let form = cx.new(|cx| PageForm::new(&session.borrow(), measure, w, cx));
                Dialog::of("Page Setup", form, *tab, desk, w, cx)
            }
            Act::PageNumbers => {
                let form = cx.new(|cx| NumberForm::new(&session.borrow(), w, cx));
                Dialog::of("Page Number Format", form, 0, desk, w, cx)
            }
            Act::MoreColumns => {
                let form = cx.new(|cx| ColumnForm::new(&session.borrow(), measure, w, cx));
                Dialog::of("Columns", form, 0, desk, w, cx)
            }
            Act::PageBorders => {
                let form = cx.new(|cx| PageBorderForm::new(&desk, &pen, w, cx));
                Dialog::of("Page Borders", form, 0, desk, w, cx)
            }
            Act::AltText => {
                let form = cx.new(|cx| AltForm::new(&session.borrow(), w, cx));
                Dialog::of("Alt Text", form, 0, desk, w, cx)
            }
            Act::TableSize => {
                let insert: Making = Session::insert_table;
                let form = cx.new(|cx| CountForm::new((5, 2), insert, w, cx));
                Dialog::of("Insert Table", form, 0, desk, w, cx)
            }
            Act::SplitCells => {
                let split: Making = |s, columns, rows| s.change_table(&TableChange::Split { columns, rows });
                let form = cx.new(|cx| CountForm::new((2, 1), split, w, cx));
                Dialog::of("Split Cells", form, 0, desk, w, cx)
            }
            Act::NewStyle | Act::ModifyStyle(_) => {
                let (draft, title) = {
                    let s = desk.read(cx).session().borrow();
                    let all = s.styles();
                    let known = all.iter().find(|c| matches!(act, Act::ModifyStyle(n) if *n == *c.draft.name));
                    let title = known.map_or("New Style".into(), |c| format!("Modify {}", style_name(&c.draft.name)));
                    (known.map_or_else(|| s.new_style(), |c| c.draft.clone()), title)
                };
                Dialog::style(draft, title.into(), desk, measure, w, cx)
            }
            _ => Dialog::paragraph(desk, if *act == Act::TabStops { 2 } else { 0 }, measure, w, cx),
        });
        let new_table = *act == Act::TableSize;
        let watch = cx.subscribe_in(&dialog, w, move |me, _, Closed { done, then }, w, cx| {
            me.dialog = None;
            me.leave(w, cx);
            if new_table && *done {
                me.turn_to(Tab::TableDesign, cx);
            }
            if let Some(act) = then.clone() {
                me.run(&Do(act), w, cx);
            }
        });
        self.dialog = Some((dialog, watch, stay));
    }

    /// Closes the menu, and what it was about has no mark any more.
    pub(crate) fn close_menu(&mut self, cx: &mut Context<Self>) -> Option<Menu> {
        let menu = self.menu.take()?;
        if let Some((_, nav)) = &self.desk {
            nav.read(cx).outline().clone().update(cx, |o, cx| o.ask(None, cx));
        }
        Some(menu)
    }

    /// Closes the menu and goes back to the text, or to the dialog that is over it.
    pub(crate) fn leave(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(cx);
        let back = match (&self.dialog, &self.desk) {
            (Some((d, ..)), _) => d.focus_handle(cx),
            (_, Some((d, _))) => d.focus_handle(cx),
            _ => self.focus.clone(),
        };
        w.focus(&back, cx);
        cx.notify();
    }

    /// What the desk asks of the window.
    pub(crate) fn on_desk(&mut self, _: &Entity<Desk>, e: &Event, w: &mut Window, cx: &mut Context<Self>) {
        match e {
            Event::Problem(text) => self.problem = Some(text.clone()),
            Event::Tab(tab) => self.turn_to(*tab, cx),
            Event::Menu(at) => {
                let t = theme();
                let Some((desk, _)) = &self.desk else { return };
                let (some, numbers, picture, table, references, mistake) = {
                    let s = desk.read(cx).session().borrow();
                    let (picture, table, references) = (picture_menu(&s), table_menu(&s), reference_menu(&s));
                    (s.any_selected(), s.numbers(), picture, table, references, mistake_menu(&s))
                };
                let mut items = if picture.is_empty() { mistake } else { vec![] };
                items.extend([
                    Item::act("scissors", t.blue, "Cut", Act::Cut, some),
                    Item::act("copy", t.blue, "Copy", Act::Copy, some),
                    Item::act("clipboard", t.blue, "Paste", Act::Paste, true),
                    Item::act("clipboard-text", t.blue, "Paste Text Only", Act::PasteText, true),
                    Item::Line,
                ]);
                if !picture.is_empty() {
                    items.extend(picture);
                    self.menu = Some(Menu::new(*at + point(px(2.0), px(2.0)), None, items, w, cx));
                    return cx.notify();
                }
                items.extend(table);
                items.extend(references);
                items.extend([Item::act("selection-all", t.violet, "Select All", Act::SelectAll, true), Item::Line]);
                if let Some(n) = numbers {
                    let act = |image, name, act, on| Item::act(image, t.green, name, act, on);
                    items.extend([
                        act("list-numbers", "Restart at 1", Act::RestartNumbers, true),
                        act("arrow-line-down", "Continue Numbering", Act::ContinueNumbers, n.can_continue),
                        act("numpad", "Set Numbering Value…", Act::NumberValue, true),
                    ]);
                }
                items.extend([
                    Item::act("text-aa", t.rose, "Font…", Act::Font, true),
                    Item::act("paragraph", t.green, "Paragraph…", Act::Paragraph, true),
                ]);
                self.menu = Some(Menu::new(*at + point(px(2.0), px(2.0)), None, items, w, cx));
            }
        }
        cx.notify();
    }

    /// Whether a tab is there now.
    fn offers(&self, tab: Tab) -> bool {
        match tab {
            Tab::Margin => self.in_margin,
            Tab::TableDesign | Tab::TableLayout => self.in_table,
            Tab::Picture => self.on_picture,
            _ => true,
        }
    }

    /// Opens a tab, if it is there by now.
    fn turn_to(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.follow_caret(cx);
        if self.offers(tab) {
            self.tab = tab;
        }
        cx.notify();
    }

    /// Turns to the tab for headers when the caret comes into one. When what a tab is about goes, the
    /// one before it is back.
    pub(crate) fn follow_caret(&mut self, cx: &App) {
        let now =
            |s: &mut Session| (s.margin().is_some(), s.cells().is_some(), s.picture().is_some_and(|p| p.changeable));
        let (margin, table, picture) = self.session(cx, now).unwrap_or_default();
        if !self.tab.comes_and_goes() {
            self.back = self.tab;
        }
        if margin && !self.in_margin {
            self.tab = Tab::Margin;
        }
        (self.in_margin, self.in_table, self.on_picture) = (margin, table, picture);
        if !self.offers(self.tab) {
            self.tab = if margin { Tab::Margin } else { self.back };
        }
    }

    fn title_bar(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let own = matches!(w.window_decorations(), Decorations::Client { .. });
        let tab = |tab: Tab, name: &'static str, cx: &mut Context<Self>| {
            let on = self.tab == tab;
            div()
                .id(name)
                .role(Role::Tab)
                .aria_label(name)
                .aria_selected(on)
                .aria_keyshortcuts(tab_key(name))
                .debug_selector(|| format!("{name} tab"))
                .track_focus(&self.tabs[tab as usize].clone().tab_stop(on))
                .px(px(18.0))
                .py(px(6.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .when(!on, |d| d.hover(|s| s.bg(t.hover)))
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |me, _, _, cx| {
                    me.show_tab(tab, cx);
                }))
                .child(listing(format!("{name} tab"), Does::Show(tab)))
                .child(name)
        };
        let control = |name: &'static str, image: &'static str, close: bool, f: fn(&mut Window, &mut App)| {
            div()
                .id(name)
                .role(Role::Button)
                .aria_label(name)
                .size(px(30.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(t.fill)
                .hover(move |s| s.bg(if close { t.danger } else { t.press }))
                .group(name)
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(move |_, w, cx| f(w, cx))
                .child(
                    icon(image, 12.0, t.quiet)
                        .group_hover(name, move |s| s.text_color(if close { t.on_accent } else { t.text })),
                )
        };
        let mut path = SharedString::default();
        let (name, edited): (SharedString, bool) = match (&self.opening, &self.desk) {
            (Some(n), _) => (n.clone(), false),
            (_, Some((d, _))) => {
                let s = d.read(cx).session().borrow();
                path = s.path().map_or(s.name().into(), |p| p.display().to_string().into());
                (s.name().into(), s.modified())
            }
            _ => ("".into(), false),
        };
        let state = match (self.saving.is_some(), edited, self.safe) {
            (true, ..) => Some("Saving…"),
            _ if self.exporting.is_some() => Some("Exporting…"),
            (_, true, _) => Some("Edited"),
            (.., true) => Some("Saved"),
            _ => None,
        };
        let save = Act::Save(After::Stay);
        let there: Vec<_> = TABS.into_iter().filter(|(t, _)| self.offers(*t)).collect();
        let on = there.iter().position(|(t, _)| *t == self.tab);
        let parts = there.into_iter().map(|(t, name)| tab(t, name, cx)).collect();
        let tabs = segments("tabs", on, parts, w, cx)
            .role(Role::TabList)
            .key_context("Tabs")
            .debug_selector(|| "tabs".into())
            .flex_shrink_1()
            .min_w_0();
        // Before the parts there is the thumb.
        let tabs = self.tab_strip.show(tabs, ["Tabs to the Left", "Tabs to the Right"], (0.0, 0.0), on.map(|i| i + 1));
        div()
            .id("title-bar")
            .relative()
            .flex()
            .items_center()
            .h(px(51.0))
            .flex_none()
            .px(px(12.0))
            .gap(px(14.0))
            .on_mouse_down(
                MouseButton::Left,
                |e, w, _| {
                    if e.click_count == 2 { w.zoom_window() } else { w.start_window_move() }
                },
            )
            .child(part(Some(Part::Top)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(tile("file-text", t.blue, 34.0).rounded_full())
                    .child(island(18.0).child(bare("floppy-disk", t.blue, "Save", save, self.desk.is_some()))),
            )
            .child(tabs.flex().flex_shrink_1().min_w_0())
            .child(part(None))
            .child(
                div()
                    .flex_1()
                    // Only the tabs give way in a narrow window.
                    .min_w(px(120.0))
                    .flex()
                    .justify_end()
                    .items_baseline()
                    .gap(px(8.0))
                    .child(tipped(
                        strong(div())
                            .id("name")
                            .debug_selector(|| "Document name".into())
                            .min_w_0()
                            .truncate()
                            .child(name),
                        path,
                    ))
                    .children(state.map(|s| div().flex_none().text_size(px(12.0)).text_color(t.quiet).child(s))),
            )
            .when(own, |d| {
                let max = if w.is_maximized() { ("Restore", "copy-simple") } else { ("Maximize", "square") };
                d.child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(control("Minimize", "minus", false, |w, _| w.minimize_window()))
                        .child(control(max.0, max.1, false, |w, _| w.zoom_window()))
                        .child(control("Close", "x", true, |w, cx| w.dispatch_action(Box::new(Do(Act::Close)), cx))),
                )
            })
    }

    /// Something to know, in a strip above the pages.
    fn strip(id: &'static str, image: &'static str, tone: Hsla, text: SharedString) -> Stateful<Div> {
        island(22.0)
            .id(id)
            .role(Role::Alert)
            .aria_label(text.clone())
            .flex_none()
            .mx(px(12.0))
            .mb(px(10.0))
            .p(px(6.0))
            .pl(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(icon(image, 22.0, tone))
            .child(div().flex_1().min_w_0().child(text))
    }

    fn banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme();
        let dismiss = |forget: fn(&mut Self), cx: &mut Context<Self>| {
            div()
                .id("dismiss")
                .role(Role::Button)
                .aria_label("Dismiss")
                .debug_selector(|| "Dismiss".into())
                .tab_index(0)
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(t.chosen_edge))
                .hover(|s| s.bg(t.hover))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |me, _, _, cx| {
                    forget(me);
                    cx.notify();
                }))
                .child(icon("x", 12.0, t.quiet))
        };
        let problem = self.problem.clone().map(|text| {
            Self::strip("problem", "warning-circle", t.danger, text).child(dismiss(|me| me.problem = None, cx))
        });
        let button = |name, act| {
            press(name, name, act, true).px(px(14.0)).py(px(6.0)).rounded_full().child(strong(div()).child(name))
        };
        let main = |name, act| button(name, act).bg(t.chosen).text_color(t.accent).hover(|s| s.bg(t.press));
        let made = self.exported.as_ref().map(|e| {
            Self::strip("exported", "check-circle", t.green, e.text.clone())
                .role(Role::Status)
                .child(main("Open PDF", Act::Show(e.path.clone())))
                .child(dismiss(|me| me.exported = None, cx))
        });
        let lost = lost(cx).map(|l| {
            let text = format!("“{}” was not saved when Write stopped {}.", l.name, ago(l.time));
            Self::strip("lost", "first-aid-kit", t.green, text.into())
                .child(button("Discard", Act::Discard).hover(|s| s.bg(t.hover)))
                .child(main("Recover", Act::Recover))
        });
        lost.into_iter().chain(problem).chain(made).map(|d| d.into_any_element()).collect()
    }

    /// Where the user is in the document, on an island that floats over the foot of the pages.
    fn status(&self, desk: &Entity<Desk>, room: Pixels, cx: &App) -> Stateful<Div> {
        let d = desk.read(cx);
        let s = d.session().borrow();
        let (page, layout) = (d.current(), s.layout());
        let mut texts = vec![format!("Page {} of {}", page + 1, layout.pages.len())];
        if layout.sections.len() > 1
            && room > px(480.0)
            && let Some(p) = layout.pages.get(page)
        {
            texts.push(format!("Section {} of {}", p.section + 1, layout.sections.len()));
        }
        let (words, chosen) = (s.words(), s.words_selected());
        let of = if chosen > 0 { format!("{} of ", thousands(chosen)) } else { String::new() };
        texts.push(format!("{of}{} {}", thousands(words), if words == 1 { "word" } else { "words" }));
        island(17.0)
            .id("status")
            .debug_selector(|| "Status".into())
            .role(Role::Status)
            .aria_label(texts.join(", "))
            .px(px(16.0))
            .gap(px(18.0))
            .children(texts.into_iter().map(|t| div().whitespace_nowrap().child(t)))
    }

    /// The zoom, across from it.
    fn zoom(&self, desk: &Entity<Desk>, room: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let scale = desk.read(cx).scale();
        let slider = (room > px(600.0)).then(|| zoom_slider(scale, LEAST, MOST, window, cx));
        island(17.0)
            .debug_selector(|| "Zoom".into())
            .px(px(5.0))
            .gap(px(2.0))
            .child(tiny("minus", "Zoom Out", Act::ZoomOut, true).size(px(26.0)))
            .children(slider)
            .child(tiny("plus", "Zoom In", Act::ZoomIn, true).size(px(26.0)))
            .child(div().w(px(42.0)).pr(px(6.0)).text_right().child(format!("{:.0}%", scale * 100.0)))
    }

    /// The strip over the foot of the pages. Only what lies on it takes the mouse.
    fn foot(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let (desk, _) = self.desk.clone()?;
        // In a narrow window there is room for what matters most.
        let beside = if self.show_nav { 12.0 + nav::width(window, cx) + nav::EDGE } else { 0.0 };
        // The ruler beside the pages stays free.
        let left = if settings(cx).rulers { ROOM.1 } else { 0.0 } + 12.0 - if self.show_nav { nav::EDGE } else { 0.0 };
        let (beside, left) = (px(beside), px(left));
        let room = window.viewport_size().width - beside - left - px(16.0);
        let (status, zoom) = (self.status(&desk, room, cx), self.zoom(&desk, room, window, cx));
        let on = |d: Div| d.h(px(34.0)).flex().items_center().occlude();
        let row = div()
            .absolute()
            .left(left)
            .right(px(16.0))
            .bottom(px(12.0))
            .flex()
            .justify_between()
            .text_size(px(12.0))
            .text_color(theme().quiet)
            .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));
        let status = [Some(status), self.told()].into_iter().flatten();
        let status = status.map(|i| i.h(px(34.0)).flex().items_center().occlude());
        Some(row.child(div().min_w_0().flex().gap(px(8.0)).children(status)).child(on(zoom)))
    }

    /// Which of the colours for sections the window has now.
    pub fn tint(&self, cx: &App) -> usize {
        self.desk.as_ref().map_or(0, |(d, _)| {
            let d = d.read(cx);
            let s = d.session().borrow();
            let layout = s.layout();
            let several = layout.sections.len() > 1;
            layout.pages.get(d.current()).filter(|_| several).map_or(0, |p| p.section % 3)
        })
    }

    /// The colour of the section that is being written, behind everything.
    fn ground(&mut self, window: &Window, cx: &App) -> AnyElement {
        let now = self.tint(cx);
        if now != self.section.1 {
            self.section = (self.section.1, now, self.section.2 + 1);
        }
        let (from, to, turn) = self.section;
        let [from, to] = [from, to].map(|i| theme().tints[i].ground);
        let slowly = Animation::new(GROUND).with_easing(ease_out);
        rounded(div().id("ground"), window)
            .absolute()
            .inset_0()
            .with_animation(("section", turn), slowly, move |d, part| d.bg(ground(between(from, to, part), theme())))
            .into_any_element()
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        size::follow(window, cx);
        self.show_look(window, cx);
        self.show_numbers(cx);
        // The mouse can let go of the edge of the pane anywhere, also outside of the window.
        if self.pulled.is_some() && !cx.has_active_drag() {
            self.pulled = None;
            cx.defer(|cx| choose(cx, |_| ()));
        }
        cx.set_global(Hushed(self.menu.is_some() || self.dialog.is_some() || self.zotero.is_some()));
        let t = theme();
        let fill = |v: gpui::StyleRefinement| v.size_full();
        // Nothing of the old document shows while the next one is on its way.
        let (desk, nav) = self.desk.clone().filter(|_| self.opening.is_none()).unzip();
        // The rulers have the desk in them.
        let rulers = self.rulers.clone().filter(|_| desk.is_some() && settings(cx).rulers);
        let desk = desk.map(|d| rulers.map_or_else(|| d.into_any_element(), IntoElement::into_any_element));
        let finder = self.finder.clone().filter(|f| self.opening.is_none() && f.read(cx).shown());
        let spelling = self.spelling.clone().filter(|p| self.opening.is_none() && p.read(cx).shown());
        let panel = finder.map(|f| appear("find", From::Above, div().child(f)));
        let panel = panel.or(spelling.map(|p| appear("spelling", From::Above, div().child(p))));
        let letters = (self.letters && desk.is_some()).then(|| transliteration::panel(&self.on_letters));
        let panel = panel.or(letters.map(|p| appear("letters", From::Above, div().child(p))));
        let panel = panel.map(|p| div().absolute().top(px(4.0)).right(px(24.0)).child(p));
        let foot = if self.opening.is_none() { self.foot(window, cx) } else { None };
        let work = div()
            .id("work")
            .flex_1()
            .min_h_0()
            .flex()
            .on_drag_move(cx.listener(Self::pull_edge))
            .when_some(nav.filter(|_| self.show_nav), |d, nav| {
                d.child(
                    island(22.0)
                        .flex_none()
                        .w(px(nav::width(window, cx)))
                        .ml(px(12.0))
                        .mb(px(12.0))
                        .overflow_hidden()
                        .child(nav.cached(fill(gpui::StyleRefinement::default()))),
                )
                .child(self.pane_edge(window, cx))
            })
            .child(
                div().flex_1().min_w_0().h_full().relative().children(desk).children(foot).children(panel).when_some(
                    self.opening.clone(),
                    |d, name| {
                        d.child(
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(14.0))
                                .text_color(t.quiet)
                                .child(format!("Opening {name}…")),
                        )
                    },
                ),
            );
        // The menu is gone before the desk hears of the same press, which may open another.
        let close = cx.listener(|me, e: &gpui::MouseDownEvent, w, cx| {
            // The button of a list closes it on its own.
            let of = me.menu.as_ref().and_then(|m| m.of);
            let on = of.and_then(|of| me.home.spots.borrow().get(&of).copied());
            if !on.is_some_and(|b| b.contains(&e.position)) {
                me.leave(w, cx);
            }
        });
        let menu = self.menu.as_ref().map(|m| m.show(window, close));
        let dialog = self.dialog.as_ref().map(|(d, ..)| d.clone().into_any_element());
        let over = dialog.or_else(|| self.waiting().map(IntoElement::into_any_element)).map(|sheet| {
            let shade = rounded(div().id("shade"), window)
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .child(appear("sheet", From::Below, div().child(sheet)));
            dim(shade)
        });
        let inside = div()
            .id("write")
            .relative()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::run))
            .on_key_down(cx.listener(Self::on_letter))
            .on_modifiers_changed(cx.listener(|me, e: &ModifiersChangedEvent, _, _| {
                me.alt = e.modifiers.alt && e.modifiers.number_of_modifiers() == 1;
            }))
            .capture_any_mouse_down(cx.listener(|me, _, w, cx| {
                me.alt = false;
                if me.tips.take().is_some() {
                    cx.notify();
                }
                me.settle_boxes(w, cx);
            }))
            .size_full()
            .flex()
            .flex_col()
            .font_family(FONT)
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(t.text)
            .bg(t.back)
            .cursor(CursorStyle::Arrow)
            .child(size::keeper().absolute())
            .child(self.ground(window, cx))
            .child(self.title_bar(window, cx))
            .child(self.ribbon(window, cx))
            .children(self.banners(cx))
            .child(work)
            .children(self.tips.as_ref().map(|t| t.show(self.tab_strip.at.clone(), self.strip.at.clone())))
            .children(menu)
            .children(over)
            .children(self.question.as_ref().map(|q| q.show(rounded(div().id("veil"), window))));
        framed(inside, window)
    }
}

// --- The frame that Write draws itself when the desktop leaves that to it -----------------------

const SHADOW: Pixels = gpui::px(12.0);
const ROUND: Pixels = gpui::px(18.0);

/// Gives something as large as the window the corners that the window has.
fn rounded(d: Stateful<Div>, window: &Window) -> Stateful<Div> {
    let Decorations::Client { tiling } = window.window_decorations() else { return d };
    d.when(!(tiling.top || tiling.left), |d| d.rounded_tl(ROUND))
        .when(!(tiling.top || tiling.right), |d| d.rounded_tr(ROUND))
        .when(!(tiling.bottom || tiling.left), |d| d.rounded_bl(ROUND))
        .when(!(tiling.bottom || tiling.right), |d| d.rounded_br(ROUND))
}

fn framed(inside: Stateful<Div>, window: &mut Window) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return inside.into_any_element();
    };
    window.set_client_inset(SHADOW);
    let t = theme();
    let edges = canvas(
        |_, w, _| {
            let all = Bounds::new(point(px(0.0), px(0.0)), w.viewport_size());
            w.insert_hitbox(all, HitboxBehavior::Normal)
        },
        |_, hitbox, w, _| {
            if let Some(e) = edge_at(w.mouse_position(), w.viewport_size()) {
                let cursor = match e {
                    ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                    ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                    ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                    ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
                };
                w.set_cursor_style(cursor, &hitbox);
            }
        },
    );
    div()
        .id("frame")
        .size_full()
        .bg(gpui::transparent_black())
        .child(edges.size_full().absolute())
        .when(!tiling.top, |d| d.pt(SHADOW))
        .when(!tiling.bottom, |d| d.pb(SHADOW))
        .when(!tiling.left, |d| d.pl(SHADOW))
        .when(!tiling.right, |d| d.pr(SHADOW))
        .on_mouse_move(|_, w, _| w.refresh())
        .on_mouse_down(MouseButton::Left, |e, w, _| {
            if let Some(edge) = edge_at(e.position, w.viewport_size()) {
                w.start_window_resize(edge);
            }
        })
        .child(
            rounded(inside, window).overflow_hidden().on_mouse_move(|_, _, cx| cx.stop_propagation()).when(
                !tiling.is_tiled(),
                |d| {
                    d.shadow(vec![
                        gpui::BoxShadow::new(px(0.0), px(2.0), t.shade.opacity(0.4)).blur_radius(SHADOW / 2.0),
                    ])
                },
            ),
        )
        .into_any_element()
}

fn edge_at(p: Point<Pixels>, s: Size<Pixels>) -> Option<ResizeEdge> {
    let (left, right) = (p.x < SHADOW, p.x > s.width - SHADOW);
    let (top, bottom) = (p.y < SHADOW, p.y > s.height - SHADOW);
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (_, true, true, _) => ResizeEdge::TopRight,
        (true, _, _, true) => ResizeEdge::BottomLeft,
        (_, true, _, true) => ResizeEdge::BottomRight,
        (true, ..) => ResizeEdge::Left,
        (_, true, ..) => ResizeEdge::Right,
        (_, _, true, _) => ResizeEdge::Top,
        (.., true) => ResizeEdge::Bottom,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn groups_of_three_digits() {
        assert_eq!(super::thousands(7), "7");
        assert_eq!(super::thousands(1234), "1,234");
        assert_eq!(super::thousands(1_234_567), "1,234,567");
    }
}
