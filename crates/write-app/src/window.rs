//! The window: title bar, ribbon, pages, desk and status bar.
use crate::{
    act::{Act, Do},
    assets::font_folder,
    desk::Desk,
    kit::{big, group, icon, press, strong, toggle, zoom_slider},
    nav::{self, Nav},
    spread::{LEAST, MOST, Zoom},
    theme::{raised, theme},
};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, CursorStyle, Decorations, Entity, FocusHandle, Focusable,
    HitboxBehavior, MouseButton, PathPromptOptions, Pixels, Point, Render, ResizeEdge, Role, SharedString, Size,
    Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowHandle, WindowOptions, canvas,
    div, point, prelude::*, px, size,
};
use std::path::{Path, PathBuf};
use write_doc::Paper;
use write_layout::fonts::Fonts;
use write_session::{Session, recent::Recent, session_name};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    File,
    View,
}

pub struct Shell {
    focus: FocusHandle,
    tab: Tab,
    show_nav: bool,
    desk: Option<(Entity<Desk>, Entity<Nav>)>,
    /// The name of the file that is being opened.
    opening: Option<SharedString>,
    work: Option<Task<()>>,
    problem: Option<SharedString>,
    recent: Recent,
    _watch: Option<Subscription>,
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
        let shell = cx.new(Shell::new);
        shell.update(cx, |s, cx| s.start(file, w, cx));
        shell
    })
}

/// Where Write keeps its own notes, such as the list of recent files.
fn state_folder() -> PathBuf {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var("XDG_STATE_HOME").or_else(|| var("HOME").map(|h| h.join(".local/state")));
    base.unwrap_or_else(std::env::temp_dir).join("write-app")
}

fn paper() -> Paper {
    let locale = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty()));
    Paper::for_locale(&locale.unwrap_or_default())
}

impl Shell {
    fn new(cx: &mut Context<Self>) -> Self {
        Shell {
            focus: cx.focus_handle(),
            tab: Tab::View,
            show_nav: true,
            desk: None,
            opening: None,
            work: None,
            problem: None,
            recent: Recent::load(&state_folder()),
            _watch: None,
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

    /// Opens a file in this window. Reading and laying out happen in the background.
    fn start(&mut self, file: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.opening = file.as_deref().map(|f| session_name(f).into());
        self.problem = None;
        window.focus(&self.focus, cx);
        let work = cx.background_spawn(async move {
            let fonts = Fonts::new(&font_folder(), true);
            match file {
                Some(f) => Session::open(&f, fonts),
                None => Ok(Session::blank(paper(), fonts)),
            }
        });
        self.work = Some(cx.spawn_in(window, async move |me, cx| {
            let result = work.await;
            let _ = me.update_in(cx, |me, w, cx| me.finish(result, w, cx));
        }));
        cx.notify();
    }

    fn finish(&mut self, result: Result<Session, write_session::Error>, w: &mut Window, cx: &mut Context<Self>) {
        self.opening = None;
        match result {
            Ok(session) => {
                if let Some(p) = session.path() {
                    self.recent.add(p);
                }
                w.set_window_title(&format!("{} - Write", session.name()));
                let desk = cx.new(|cx| Desk::new(session, cx));
                let nav = cx.new(|cx| Nav::new(desk.clone(), cx));
                w.focus(&desk.focus_handle(cx), cx);
                self._watch = Some(cx.observe(&desk, |_, _, cx| cx.notify()));
                self.desk = Some((desk, nav));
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

    fn ask_for_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                Ok(Err(_)) => {
                    me.problem = Some(
                        "The window for choosing a file could not be shown. Start Write with the file's name instead."
                            .into(),
                    );
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();
    }

    /// Opens a file here if this window holds nothing yet, and otherwise in a window of its own.
    fn open(&mut self, file: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let unused = self.desk.as_ref().is_none_or(|(d, _)| d.read(cx).session().borrow().path().is_none());
        if unused {
            self.start(Some(file), w, cx);
        } else {
            self.another(Some(file), cx);
        }
    }

    fn another(&mut self, file: Option<PathBuf>, cx: &mut Context<Self>) {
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

    fn run(&mut self, Do(act): &Do, w: &mut Window, cx: &mut Context<Self>) {
        let desk = |f: &mut dyn FnMut(&mut Desk, &mut Context<Desk>), cx: &mut Context<Self>| {
            if let Some((d, _)) = &self.desk {
                d.update(cx, |d, cx| f(d, cx));
            }
        };
        match act {
            Act::New => self.another(None, cx),
            Act::Open => self.ask_for_file(w, cx),
            Act::OpenFile(f) => self.open(f.clone(), w, cx),
            Act::Close => w.remove_window(),
            Act::ZoomIn => desk(&mut |d, cx| d.step_zoom(true, cx), cx),
            Act::ZoomOut => desk(&mut |d, cx| d.step_zoom(false, cx), cx),
            Act::Zoom(z) => desk(&mut |d, cx| d.set_zoom(*z, None, cx), cx),
            Act::Scroll(part) => desk(&mut |d, cx| d.turn(*part, cx), cx),
            Act::GoStart => desk(&mut |d, cx| d.go_to_page(0, cx), cx),
            Act::GoEnd => desk(&mut |d, cx| d.go_to_page(d.pages().saturating_sub(1), cx), cx),
            Act::NextPage => desk(&mut |d, cx| d.go_to_page((d.current() + 1).min(d.pages() - 1), cx), cx),
            Act::PreviousPage => desk(&mut |d, cx| d.go_to_page(d.current().saturating_sub(1), cx), cx),
            Act::ToggleNav => {
                self.show_nav = !self.show_nav;
                cx.notify();
            }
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
                .tab_index(0)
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
        let control = |name: &'static str, image: &'static str, close: bool, f: fn(&mut Window)| {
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
                .on_click(move |_, w, _| f(w))
                .child(
                    icon(image, 12.0, t.quiet)
                        .group_hover(name, move |s| s.text_color(if close { t.on_accent } else { t.text })),
                )
        };
        let name: SharedString = match (&self.opening, &self.desk) {
            (Some(n), _) => n.clone(),
            (_, Some((d, _))) => d.read(cx).session().borrow().name().into(),
            _ => "".into(),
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
            .child(
                div().id("tabs").role(Role::TabList).flex().gap(px(2.0)).child(tab(Tab::File, "File", cx)).child(tab(
                    Tab::View,
                    "View",
                    cx,
                )),
            )
            .child(strong(div()).absolute().left_1_4().right_1_4().text_center().truncate().child(name))
            .child(div().flex_1())
            .when(own, |d| {
                let max = if w.is_maximized() { ("Restore", "copy-simple") } else { ("Maximize", "square") };
                d.child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(control("Minimize", "minus", false, |w| w.minimize_window()))
                        .child(control(max.0, max.1, false, |w| w.zoom_window()))
                        .child(control("Close", "x", true, |w| w.remove_window())),
                )
            })
    }

    fn ribbon(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let content = match self.tab {
            Tab::File => self.file_tab(),
            Tab::View => self.view_tab(cx),
        };
        div()
            .id("ribbon")
            .role(Role::Toolbar)
            .flex_none()
            .mx(px(12.0))
            .mb(px(10.0))
            .px(px(4.0))
            .rounded(px(16.0))
            .bg(t.surface)
            .shadow(raised())
            .flex()
            .overflow_hidden()
            .child(content)
    }

    fn file_tab(&self) -> AnyElement {
        let t = theme();
        let files: Vec<_> = self.recent.files().take(6).map(Path::to_path_buf).collect();
        let none = files.is_empty();
        let cards = files.into_iter().enumerate().map(|(i, p)| {
            let folder = p.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
            let name = session_name(&p);
            press(("recent", i), format!("Open {}", p.display()), Act::OpenFile(p))
                .w(px(168.0))
                .h(px(72.0))
                .rounded(px(12.0))
                .bg(t.tile)
                .hover(|s| s.bg(t.chosen))
                .active(|s| s.bg(t.press))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("file-doc-duo", 28.0, t.blue))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(strong(div()).truncate().child(name))
                        .child(div().text_size(px(11.0)).text_color(t.faint).truncate().child(folder)),
                )
        });
        div()
            .flex()
            .child(group(
                "Document",
                none,
                div().flex().gap(px(2.0)).child(big("file-plus-duo", t.blue, "New", Act::New)).child(big(
                    "folder-open-duo",
                    t.amber,
                    "Open",
                    Act::Open,
                )),
            ))
            .when(!none, |d| d.child(group("Recent", true, div().flex().gap(px(6.0)).children(cards))))
            .into_any_element()
    }

    fn view_tab(&self, cx: &App) -> AnyElement {
        let t = theme();
        let desk = self.desk.as_ref().map(|d| d.0.read(cx));
        let zoom = desk.map(|d| (d.zoom(), d.scale()));
        let fit = |z: Zoom| zoom.is_some_and(|(now, _)| now == z);
        let whole = zoom.is_some_and(|(_, s)| (s - 1.0).abs() < 0.001);
        let row = |d: gpui::Div| d.flex().gap(px(2.0));
        row(div())
            .gap(px(0.0))
            .child(group(
                "Show",
                false,
                toggle("sidebar-simple-duo", t.blue, "Navigation Pane", Act::ToggleNav, self.show_nav),
            ))
            .child(group(
                "Zoom",
                false,
                row(div())
                    .child(big("magnifying-glass-minus-duo", t.green, "Zoom Out", Act::ZoomOut))
                    .child(big("magnifying-glass-plus-duo", t.green, "Zoom In", Act::ZoomIn))
                    .child(toggle("file-duo", t.green, "100%", Act::Zoom(Zoom::Free(1.0)), whole)),
            ))
            .child(group(
                "Fit",
                true,
                row(div())
                    .child(toggle("file-duo", t.amber, "One Page", Act::Zoom(Zoom::Page), fit(Zoom::Page)))
                    .child(toggle(
                        "squares-four-duo",
                        t.amber,
                        "Multiple Pages",
                        Act::Zoom(Zoom::Many),
                        fit(Zoom::Many),
                    ))
                    .child(toggle(
                        "arrows-horizontal-duo",
                        t.amber,
                        "Page Width",
                        Act::Zoom(Zoom::Width),
                        fit(Zoom::Width),
                    )),
            ))
            .into_any_element()
    }

    fn banner(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let t = theme();
        let text = self.problem.clone()?;
        Some(
            div()
                .id("problem")
                .role(Role::Alert)
                .flex_none()
                .mx(px(12.0))
                .mb(px(10.0))
                .p(px(6.0))
                .pl(px(14.0))
                .rounded(px(12.0))
                .bg(t.surface)
                .shadow(raised())
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("warning-circle-duo", 22.0, t.danger))
                .child(div().flex_1().min_w_0().child(text))
                .child(
                    div()
                        .id("dismiss")
                        .role(Role::Button)
                        .aria_label("Dismiss")
                        .size(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.0))
                        .hover(|s| s.bg(t.hover))
                        .on_click(cx.listener(|me, _, _, cx| {
                            me.problem = None;
                            cx.notify();
                        }))
                        .child(icon("x", 12.0, t.quiet)),
                ),
        )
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
            let words = s.words();
            texts.push(format!("{} {}", thousands(words), if words == 1 { "word" } else { "words" }));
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
        let t = theme();
        let fill = |v: gpui::StyleRefinement| v.size_full();
        let (desk, nav) = self.desk.clone().unzip();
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
            .child(div().flex_1().min_w_0().h_full().children(desk).when_some(self.opening.clone(), |d, name| {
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
            }));
        let inside = div()
            .id("write")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::run))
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
            .child(self.ribbon(cx))
            .children(self.banner(cx))
            .child(work)
            .child(self.status(window, cx));
        framed(inside, window)
    }
}

// --- The frame that Write draws itself when the desktop leaves that to it -----------------------

const SHADOW: Pixels = px(12.0);
const ROUND: Pixels = px(14.0);

fn framed(inside: gpui::Stateful<gpui::Div>, window: &mut Window) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return inside.into_any_element();
    };
    window.set_client_inset(SHADOW);
    let t = theme();
    let open = |a: bool, b: bool| !(a || b);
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
    let (tl, tr) = (open(tiling.top, tiling.left), open(tiling.top, tiling.right));
    let (bl, br) = (open(tiling.bottom, tiling.left), open(tiling.bottom, tiling.right));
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
            inside
                .when(tl, |d| d.rounded_tl(ROUND))
                .when(tr, |d| d.rounded_tr(ROUND))
                .when(bl, |d| d.rounded_bl(ROUND))
                .when(br, |d| d.rounded_br(ROUND))
                .overflow_hidden()
                .on_mouse_move(|_, _, cx| cx.stop_propagation())
                .when(!tiling.is_tiled(), |d| {
                    d.shadow(vec![
                        gpui::BoxShadow::new(px(0.0), px(2.0), t.shade.opacity(0.4)).blur_radius(SHADOW / 2.0),
                    ])
                }),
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
