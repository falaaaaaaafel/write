//! The window: title bar, ribbon, pages, desk and status bar.
use crate::{
    act::{Act, After, Do},
    amount::Measure,
    desk::{Desk, Event},
    dialog::{Closed, Dialog, StartForm},
    files::{Keeping, Request, ago, lost, paper, state_folder},
    finder::Finder,
    home::{Home, style_name},
    kit::{Hushed, bare, icon, press, strong, zoom_slider},
    nav::{self, Nav},
    page_form::{NumberForm, PageForm},
    pages::Boxes,
    picture_tab::{AltForm, picture_menu},
    popup::{Item, Menu, Question, Turn},
    spread::{LEAST, MOST},
    theme::{raised, theme},
};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, CursorStyle, Decorations, Div, Entity, FocusHandle, Focusable,
    HitboxBehavior, Hsla, MouseButton, Pixels, Point, Render, ResizeEdge, Role, SharedString, Size, Stateful,
    Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowHandle, WindowOptions, canvas,
    div, point, prelude::*, px, size,
};
use std::path::PathBuf;
use write_session::{Session, recent::Recent};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tab {
    File,
    Home,
    Insert,
    Layout,
    View,
    /// Headers and footers. It is there while one is being written.
    Margin,
    /// The same for a picture, while one is selected.
    Picture,
}

const TABS: [(Tab, &str); 7] = [
    (Tab::File, "File"),
    (Tab::Home, "Home"),
    (Tab::Insert, "Insert"),
    (Tab::Layout, "Layout"),
    (Tab::View, "View"),
    (Tab::Margin, "Header & Footer"),
    (Tab::Picture, "Picture Format"),
];

pub struct Shell {
    pub(crate) focus: FocusHandle,
    pub(crate) tab: Tab,
    tabs: [FocusHandle; TABS.len()],
    /// The last of the tabs that are always there, to go back to when another one goes.
    back: Tab,
    /// Whether a header is being written, and whether a picture is selected.
    in_margin: bool,
    on_picture: bool,
    pub(crate) show_nav: bool,
    pub(crate) desk: Option<(Entity<Desk>, Entity<Nav>)>,
    /// The name of the file that is being opened.
    pub(crate) opening: Option<SharedString>,
    pub(crate) work: Option<Task<()>>,
    pub(crate) problem: Option<SharedString>,
    pub(crate) question: Option<Question>,
    pub(crate) menu: Option<Menu>,
    dialog: Option<(Entity<Dialog>, Subscription)>,
    pub(crate) home: Home,
    pub(crate) boxes: Boxes,
    pub(crate) finder: Option<Entity<Finder>>,
    /// The save that is under way, and the one that waits for it.
    pub(crate) saving: Option<Task<()>>,
    pub(crate) next: Option<Request>,
    /// Set for a moment after everything was saved.
    pub(crate) safe: bool,
    pub(crate) keeping: Keeping,
    pub(crate) recent: Recent,
    pub(crate) watch: Vec<Subscription>,
}

/// Opens a window with a file or, without one, an empty document.
pub fn open_window(file: Option<PathBuf>, cx: &mut App) -> Task<gpui::Result<WindowHandle<Shell>>> {
    let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Write".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        window_min_size: Some(size(px(720.0), px(480.0))),
        app_id: Some("write-app".into()),
        ..Default::default()
    };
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
        Shell {
            home: Home::new(w, cx),
            boxes: Boxes::new(w, cx),
            finder: None,
            focus: cx.focus_handle(),
            tab: Tab::Home,
            tabs: [(); TABS.len()].map(|()| cx.focus_handle()),
            back: Tab::Home,
            in_margin: false,
            on_picture: false,
            show_nav: true,
            desk: None,
            opening: None,
            work: None,
            problem: None,
            question: None,
            menu: None,
            dialog: None,
            saving: None,
            next: None,
            safe: false,
            keeping: Keeping::default(),
            recent: Recent::load(&state_folder(cx)),
            watch: vec![],
        }
    }

    /// The desk, for tests.
    pub fn desk(&self) -> Option<&Entity<Desk>> {
        self.desk.as_ref().map(|d| &d.0)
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
        let asked = self.question.is_some();
        if let Some(q) = &self.question {
            if *act != Act::Escape && !q.answers.iter().any(|a| a.1 == *act) {
                return;
            }
            self.question = None;
        }
        // A dialog has buttons of its own. Of the keys only those that lead through it are for it.
        if let Some((d, _)) = &self.dialog {
            match act {
                Act::FocusNext => Dialog::step(d, false, w, cx),
                Act::FocusPrevious => Dialog::step(d, true, w, cx),
                Act::Escape if !asked => {
                    self.dialog = None;
                    self.leave(w, cx);
                }
                _ => {}
            }
            return cx.notify();
        }
        let menu = self.menu.take();
        let open = menu.as_ref().and_then(|m| m.of);
        self.remember(act);
        if *act == Act::Escape {
            self.forget_boxes(cx);
        }
        let finding = self.finder.as_ref().is_some_and(|f| f.read(cx).shown());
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
            if *act == Act::CloseFind || (*act == Act::Escape && menu.is_none() && !asked) {
                f.update(cx, |f, cx| f.close(cx));
            }
        }
        match act {
            Act::Drop(of) if open != Some(*of) => self.unfold(*of, w, cx),
            Act::FocusNext => return w.focus_next(cx),
            Act::FocusPrevious => return w.focus_prev(cx),
            Act::FocusRibbon => return self.tabs[self.tab as usize].focus(w, cx),
            Act::New => self.another(None, cx),
            Act::Open => self.ask_for_file(w, cx),
            Act::OpenFile(f) => self.open(f.clone(), w, cx),
            Act::Save(after) => self.save(None, false, *after, w, cx),
            Act::SaveAs(after) => self.ask_where(*after, w, cx),
            Act::SaveOver(to, after) => self.save(to.clone(), true, *after, w, cx),
            Act::Close => {
                if self.may_close(w, cx) {
                    return w.remove_window();
                }
                return cx.notify();
            }
            Act::Abandon => return w.remove_window(),
            Act::Recover => self.recover(w, cx),
            Act::Discard => self.discard(cx),
            Act::ToggleNav => self.show_nav = !self.show_nav,
            Act::StyleMenu(name) => self.style_menu(name, w, cx),
            Act::Paragraph | Act::NumberValue | Act::NewStyle | Act::ModifyStyle(_) => self.ask(act, w, cx),
            Act::PageSetup(_) | Act::PageNumbers | Act::AltText => self.ask(act, w, cx),
            Act::InsertPicture => self.ask_for_pictures(false, w, cx),
            Act::ChangePicture => self.ask_for_pictures(true, w, cx),
            // It has closed something else.
            Act::Escape if menu.is_some() || asked || finding => {}
            _ => {
                if let Some((d, _)) = &self.desk {
                    d.update(cx, |d, cx| d.run(act, cx));
                }
            }
        }
        // The text has the caret again, whatever was pressed.
        if self.question.is_none() && self.menu.is_none() && self.dialog.is_none() {
            self.leave(w, cx);
        }
        cx.notify();
    }

    /// Opens the dialog for this.
    fn ask(&mut self, act: &Act, w: &mut Window, cx: &mut Context<Self>) {
        let Some((desk, _)) = self.desk.clone() else { return };
        let measure = Measure::with(paper());
        let session = desk.read(cx).session().clone();
        let dialog = cx.new(|cx| match act {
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
            Act::AltText => {
                let form = cx.new(|cx| AltForm::new(&session.borrow(), w, cx));
                Dialog::of("Alt Text", form, 0, desk, w, cx)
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
            _ => Dialog::paragraph(desk, measure, w, cx),
        });
        let watch = cx.subscribe_in(&dialog, w, |me, _, Closed, w, cx| {
            me.dialog = None;
            me.leave(w, cx);
        });
        self.dialog = Some((dialog, watch));
    }

    /// Closes the menu and goes back to the text, or to the dialog that is over it.
    pub(crate) fn leave(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let back = match (&self.dialog, &self.desk) {
            (Some((d, _)), _) => d.focus_handle(cx),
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
            Event::Picture => {
                self.follow_caret(cx);
                if self.offers(Tab::Picture) {
                    self.tab = Tab::Picture;
                }
            }
            Event::Menu(at) => {
                let t = theme();
                let Some((desk, _)) = &self.desk else { return };
                let (some, numbers, picture) = {
                    let s = desk.read(cx).session().borrow();
                    (s.any_selected(), s.numbers(), picture_menu(&s))
                };
                let mut items = vec![
                    Item::act("scissors-duo", t.blue, "Cut", Act::Cut, some),
                    Item::act("copy-duo", t.blue, "Copy", Act::Copy, some),
                    Item::act("clipboard-duo", t.blue, "Paste", Act::Paste, true),
                    Item::act("clipboard-text-duo", t.blue, "Paste Text Only", Act::PasteText, true),
                    Item::Line,
                ];
                if !picture.is_empty() {
                    items.extend(picture);
                    self.menu = Some(Menu::new(*at + point(px(2.0), px(2.0)), None, items, w, cx));
                    return cx.notify();
                }
                items
                    .extend([Item::act("selection-all-duo", t.violet, "Select All", Act::SelectAll, true), Item::Line]);
                if let Some(n) = numbers {
                    let act = |image, name, act, on| Item::act(image, t.green, name, act, on);
                    items.extend([
                        act("list-numbers-duo", "Restart at 1", Act::RestartNumbers, true),
                        act("arrow-line-down-duo", "Continue Numbering", Act::ContinueNumbers, n.can_continue),
                        act("numpad-duo", "Set Numbering Value…", Act::NumberValue, true),
                    ]);
                }
                items.push(Item::act("paragraph-duo", t.green, "Paragraph…", Act::Paragraph, true));
                self.menu = Some(Menu::new(*at + point(px(2.0), px(2.0)), None, items, w, cx));
            }
        }
        cx.notify();
    }

    /// Whether a tab is there now.
    fn offers(&self, tab: Tab) -> bool {
        match tab {
            Tab::Margin => self.in_margin,
            Tab::Picture => self.on_picture,
            _ => true,
        }
    }

    /// Turns to the tab for headers when the caret comes into one. When what a tab is about goes, the
    /// one before it is back.
    pub(crate) fn follow_caret(&mut self, cx: &App) {
        let now = |s: &mut Session| (s.margin().is_some(), s.picture().is_some_and(|p| p.changeable));
        let (margin, picture) = self.session(cx, now).unwrap_or_default();
        if !matches!(self.tab, Tab::Margin | Tab::Picture) {
            self.back = self.tab;
        }
        if margin && !self.in_margin {
            self.tab = Tab::Margin;
        }
        (self.in_margin, self.on_picture) = (margin, picture);
        if !self.offers(self.tab) {
            self.tab = if margin { Tab::Margin } else { self.back };
        }
    }

    fn title_bar(&self, w: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let own = matches!(w.window_decorations(), Decorations::Client { .. });
        let tab = |tab: Tab, name: &'static str, cx: &mut Context<Self>| {
            let on = self.tab == tab;
            div()
                .id(name)
                .role(Role::Tab)
                .aria_label(name)
                .aria_selected(on)
                .debug_selector(|| format!("{name} tab"))
                .track_focus(&self.tabs[tab as usize].clone().tab_stop(true))
                .px(px(12.0))
                .py(px(7.0))
                .rounded(px(9.0))
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(t.accent))
                .when(on, |d| {
                    d.bg(t.surface).text_color(t.accent).font_weight(gpui::FontWeight::SEMIBOLD).shadow(vec![
                        gpui::BoxShadow::new(px(0.0), px(1.0), t.shade.opacity(0.16)).blur_radius(px(3.0)),
                    ])
                })
                .when(!on, |d| d.text_color(t.quiet).hover(|s| s.bg(t.surface.opacity(0.6))))
                .on_mouse_down(MouseButton::Left, |_, w, cx| {
                    w.prevent_default();
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |me, _, _, cx| {
                    me.tab = tab;
                    cx.notify();
                }))
                .child(name)
        };
        let control = |name: &'static str, image: &'static str, close: bool, f: fn(&mut Window, &mut App)| {
            div()
                .id(name)
                .role(Role::Button)
                .aria_label(name)
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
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
        let (name, edited): (SharedString, bool) = match (&self.opening, &self.desk) {
            (Some(n), _) => (n.clone(), false),
            (_, Some((d, _))) => {
                let s = d.read(cx).session().borrow();
                (s.name().into(), s.modified())
            }
            _ => ("".into(), false),
        };
        let state = match (self.saving.is_some(), edited, self.safe) {
            (true, ..) => Some("Saving…"),
            (_, true, _) => Some("Edited"),
            (.., true) => Some("Saved"),
            _ => None,
        };
        div()
            .id("title-bar")
            .relative()
            .flex()
            .items_center()
            .h(px(52.0))
            .flex_none()
            .px(px(12.0))
            .gap(px(14.0))
            .on_mouse_down(
                MouseButton::Left,
                |e, w, _| {
                    if e.click_count == 2 { w.zoom_window() } else { w.start_window_move() }
                },
            )
            .child(
                div().size(px(34.0)).rounded(px(10.0)).bg(t.accent).flex().items_center().justify_center().child(icon(
                    "file-text-fill",
                    20.0,
                    t.on_accent,
                )),
            )
            .child(bare("floppy-disk-duo", t.blue, "Save", Act::Save(After::Stay), self.desk.is_some()))
            .child(
                div()
                    .id("tabs")
                    .role(Role::TabList)
                    .flex()
                    .gap(px(2.0))
                    .children(TABS.iter().filter(|(t, _)| self.offers(*t)).map(|(t, name)| tab(*t, name, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .items_baseline()
                    .gap(px(8.0))
                    .child(strong(div()).min_w_0().truncate().child(name))
                    .children(state.map(|s| div().flex_none().text_size(px(12.0)).text_color(t.faint).child(s))),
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
        div()
            .id(id)
            .role(Role::Alert)
            .aria_label(text.clone())
            .flex_none()
            .mx(px(12.0))
            .mb(px(10.0))
            .p(px(6.0))
            .pl(px(14.0))
            .rounded(px(12.0))
            .bg(theme().surface)
            .shadow(raised())
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(icon(image, 22.0, tone))
            .child(div().flex_1().min_w_0().child(text))
    }

    fn banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme();
        let problem = self.problem.clone().map(|text| {
            Self::strip("problem", "warning-circle-duo", t.danger, text).child(
                div()
                    .id("dismiss")
                    .role(Role::Button)
                    .aria_label("Dismiss")
                    .tab_index(0)
                    .size(px(32.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .focus_visible(|s| s.border_color(t.accent))
                    .hover(|s| s.bg(t.hover))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                    .on_click(cx.listener(|me, _, _, cx| {
                        me.problem = None;
                        cx.notify();
                    }))
                    .child(icon("x", 12.0, t.quiet)),
            )
        });
        let lost = lost(cx).map(|l| {
            let text = format!("“{}” was not saved when Write stopped {}.", l.name, ago(l.time));
            let button = |name, act| {
                press(name, name, act, true).px(px(12.0)).py(px(6.0)).rounded(px(8.0)).child(strong(div()).child(name))
            };
            Self::strip("lost", "first-aid-kit-duo", t.green, text.into())
                .child(button("Discard", Act::Discard).hover(|s| s.bg(t.hover)))
                .child(button("Recover", Act::Recover).bg(t.chosen).text_color(t.accent).hover(|s| s.bg(t.press)))
        });
        lost.into_iter().chain(problem).map(|d| d.into_any_element()).collect()
    }

    fn status(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let bar = div()
            .id("status")
            .role(Role::Status)
            .flex_none()
            .h(px(30.0))
            .px(px(16.0))
            .flex()
            .items_center()
            .gap(px(20.0))
            .text_size(px(12.0))
            .text_color(t.quiet);
        let Some((desk, _)) = &self.desk else { return bar };
        let (scale, texts) = {
            let d = desk.read(cx);
            let s = d.session().borrow();
            let (page, layout) = (d.current(), s.layout());
            let mut texts = vec![format!("Page {} of {}", page + 1, layout.pages.len())];
            if layout.sections.len() > 1
                && let Some(p) = layout.pages.get(page)
            {
                texts.push(format!("Section {} of {}", p.section + 1, layout.sections.len()));
            }
            let (words, chosen) = (s.words(), s.words_selected());
            let of = if chosen > 0 { format!("{} of ", thousands(chosen)) } else { String::new() };
            texts.push(format!("{of}{} {}", thousands(words), if words == 1 { "word" } else { "words" }));
            (d.scale(), texts)
        };
        bar.children(texts.into_iter().map(|t| div().child(t))).child(div().flex_1()).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(zoom_slider(scale, LEAST, MOST, window, cx))
                .child(div().w(px(38.0)).text_right().child(format!("{:.0}%", scale * 100.0))),
        )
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
        self.show_look(window, cx);
        self.show_numbers(cx);
        cx.set_global(Hushed(self.menu.is_some() || self.dialog.is_some()));
        let t = theme();
        let fill = |v: gpui::StyleRefinement| v.size_full();
        let (desk, nav) = self.desk.clone().unzip();
        let finder = self.finder.clone().filter(|f| f.read(cx).shown());
        let panel = finder.map(|f| div().absolute().top(px(4.0)).right(px(24.0)).child(f));
        let work = div()
            .flex_1()
            .min_h_0()
            .flex()
            .when_some(nav.filter(|_| self.show_nav), |d, nav| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(nav::WIDTH))
                        .ml(px(12.0))
                        .rounded(px(16.0))
                        .bg(t.surface)
                        .shadow(raised())
                        .overflow_hidden()
                        .child(nav.cached(fill(gpui::StyleRefinement::default()))),
                )
            })
            .child(div().flex_1().min_w_0().h_full().relative().children(desk).children(panel).when_some(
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
            ));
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
        let dialog = self.dialog.as_ref().map(|(d, _)| {
            rounded(div().id("shade"), window)
                .absolute()
                .inset_0()
                .occlude()
                .bg(t.shade.opacity(0.16))
                .flex()
                .items_center()
                .justify_center()
                .child(d.clone())
        });
        let inside = div()
            .id("write")
            .relative()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::run))
            .capture_any_mouse_down(cx.listener(|me, _, w, cx| me.settle_boxes(w, cx)))
            .size_full()
            .flex()
            .flex_col()
            .font_family("Figtree")
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(t.text)
            .bg(t.back)
            .cursor(CursorStyle::Arrow)
            .child(self.title_bar(window, cx))
            .child(self.ribbon(window, cx))
            .children(self.banners(cx))
            .child(work)
            .child(self.status(window, cx))
            .children(menu)
            .children(dialog)
            .children(self.question.as_ref().map(|q| q.show(rounded(div().id("veil"), window))));
        framed(inside, window)
    }
}

// --- The frame that Write draws itself when the desktop leaves that to it -----------------------

const SHADOW: Pixels = px(12.0);
const ROUND: Pixels = px(14.0);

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
