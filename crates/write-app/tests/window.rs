//! What the commands do, tried on a real window without a screen.
use gpui::{
    EntityInputHandler, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use write_app::{
    act::{self, Act, After, Do},
    assets,
    desk::Desk,
    files::State,
    spread::Zoom,
    window::{Shell, open_window},
};
use write_layout::fonts::Fonts;
use write_session::{Motion, Session};

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/coastal-restoration-handbook.docx")
}

/// A folder for one test, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let f = std::env::temp_dir().join(format!("write-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        Folder(f)
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct App {
    shell: gpui::WindowHandle<Shell>,
    cx: VisualTestContext,
    folder: Folder,
}

fn start(file: Option<PathBuf>, cx: &mut TestAppContext) -> App {
    let name = std::thread::current().name().unwrap_or("test").to_string();
    start_in(Folder::new(&name), file, cx)
}

fn start_in(folder: Folder, file: Option<PathBuf>, cx: &mut TestAppContext) -> App {
    cx.executor().allow_parking();
    cx.update(|cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
        cx.set_global(State(folder.at("state")));
    });
    let window = cx.update(|cx| open_window(file, cx));
    let shell = cx.foreground_executor().block_test(window).unwrap();
    let cx = VisualTestContext::from_window(shell.into(), cx);
    cx.run_until_parked();
    App { shell, cx, folder }
}

/// The paragraphs of a file, one on each line.
fn text_of(file: &Path) -> String {
    let fonts = Fonts::new(&assets::font_folder(), false);
    lines(&Session::open(file, fonts).unwrap())
}

fn lines(s: &Session) -> String {
    let paras = s.snapshot().body().paras();
    paras.iter().map(|p| p.plain().to_string()).collect::<Vec<_>>().join("\n")
}

impl App {
    fn run(&mut self, act: Act) {
        self.cx.dispatch_action(Do(act));
        self.cx.run_until_parked();
    }
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }
    /// Presses a button that has the focus.
    fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        let down = KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false };
        self.cx.simulate_event(down);
        self.cx.simulate_event(KeyUpEvent { keystroke });
    }
    fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }
    fn desk<T>(&mut self, f: impl FnOnce(&Desk) -> T) -> T {
        self.shell.read_with(&self.cx, |s, cx| f(s.desk().expect("a document is open").read(cx))).unwrap()
    }
    fn session<T>(&mut self, f: impl FnOnce(&Session) -> T) -> T {
        self.desk(|d| f(&d.session().borrow()))
    }
    fn text(&mut self) -> String {
        self.session(lines)
    }
    /// The selected text.
    fn chosen(&mut self) -> String {
        self.session(|s| s.copy().map(|c| c.text().to_string()).unwrap_or_default())
    }
    /// The page that is looked at and the scale.
    fn view(&mut self) -> (usize, f32) {
        self.desk(|d| (d.current(), d.scale()))
    }
    /// Where the caret is in the window.
    fn caret(&mut self) -> Point<Pixels> {
        self.desk(|d| d.caret_bounds().expect("there is a caret").center())
    }
    fn click(&mut self, at: Point<Pixels>, button: MouseButton, count: usize, modifiers: Modifiers) {
        let down = MouseDownEvent { position: at, button, modifiers, click_count: count, first_mouse: false };
        self.cx.simulate_event(down);
        self.cx.simulate_event(MouseUpEvent { position: at, button, modifiers, click_count: count });
    }
    fn problem(&mut self) -> Option<String> {
        self.shell.read_with(&self.cx, |s, _| s.problem().map(|p| p.to_string())).unwrap()
    }
    fn question(&mut self) -> Option<String> {
        self.shell.read_with(&self.cx, |s, _| s.question().map(|p| p.to_string())).unwrap()
    }
    fn choose_new(&mut self, file: PathBuf) {
        assert!(self.cx.did_prompt_for_new_path());
        self.cx.simulate_new_path_selection(|_| Some(file));
        self.cx.run_until_parked();
    }
    fn windows(&self) -> usize {
        self.cx.windows().len()
    }
}

#[gpui::test]
fn a_file_opens_and_its_pages_can_be_visited(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    assert_eq!(app.view(), (0, 1.0));
    app.keys("ctrl-end");
    assert_eq!(app.view().0, 4);
    app.keys("ctrl-pageup");
    assert_eq!(app.view().0, 3);
    app.run(Act::NextPage);
    assert_eq!(app.view().0, 4);
    app.keys("ctrl-home");
    assert_eq!(app.view().0, 0);
    // The caret goes along by whole screens, and back to where it was.
    let from = app.caret();
    app.keys("pagedown pagedown");
    assert!(app.view().0 > 0);
    app.keys("pageup pageup");
    assert_eq!((app.view().0, app.caret()), (0, from));
}

#[gpui::test]
fn the_scale_changes_and_the_page_stays(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.run(Act::NextPage);
    app.run(Act::ZoomIn);
    assert_eq!(app.view(), (1, 1.1));
    app.run(Act::ZoomOut);
    app.run(Act::ZoomOut);
    assert_eq!(app.view(), (1, 0.9));
    app.run(Act::Zoom(Zoom::Free(1.0)));
    assert_eq!(app.view(), (1, 1.0));
    app.run(Act::Zoom(Zoom::Page));
    let (page, scale) = app.view();
    assert!(page == 1 && scale < 1.0);
    app.run(Act::Zoom(Zoom::Width));
    let (page, scale) = app.view();
    assert!(page == 1 && scale > 1.0);
    app.run(Act::Zoom(Zoom::Many));
    let (page, scale) = app.view();
    assert!(page <= 2 && scale < 1.0);
}

#[gpui::test]
fn the_navigation_pane_shows_and_leads_to_pages(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    // The second page is next to the first.
    app.cx.simulate_click(point(px(180.0), px(330.0)), Modifiers::none());
    app.cx.run_until_parked();
    assert_eq!(app.view().0, 1);
    app.run(Act::Zoom(Zoom::Width));
    let with = app.view().1;
    app.run(Act::ToggleNav);
    assert!(app.view().1 > with, "the desk gets the room of the pane");
    app.run(Act::ToggleNav);
    assert_eq!(app.view().1, with);
}

#[gpui::test]
fn a_file_that_cannot_be_opened_leaves_an_empty_document(cx: &mut TestAppContext) {
    let mut app = start(Some("/nowhere/lost.docx".into()), cx);
    assert_eq!(app.view().0, 0);
    let text = app.problem().unwrap();
    assert!(text.contains("lost.docx"), "{text}");
}

#[gpui::test]
fn new_and_open_leave_the_document_alone(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    assert_eq!(app.windows(), 1);
    app.run(Act::New);
    assert_eq!(app.windows(), 2);
    let other = app.folder.at("other.docx");
    std::fs::copy(sample(), &other).unwrap();
    app.run(Act::OpenFile(other.clone()));
    assert_eq!(app.windows(), 3);
    // What is open already does not open again.
    app.run(Act::OpenFile(other));
    app.run(Act::OpenFile(sample()));
    assert_eq!(app.windows(), 3);
    app.run(Act::Close);
    assert_eq!(app.windows(), 2);
}

#[gpui::test]
fn typing_saving_and_opening_again(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Tidal notes");
    app.keys("enter");
    app.typed("Low water at six.");
    app.keys("shift-enter tab");
    app.typed("Rain");
    assert_eq!(app.text(), "Tidal notes\nLow water at six.\n\tRain");
    assert!(app.session(|s| s.modified()));

    app.keys("ctrl-s");
    let suggested = std::cell::Cell::new(false);
    let file = app.folder.at("notes");
    app.cx.simulate_new_path_selection(|_| {
        suggested.set(true);
        Some(file.clone())
    });
    app.cx.run_until_parked();
    assert!(suggested.get());
    let file = app.folder.at("notes.docx");
    assert_eq!(text_of(&file), app.text());
    assert!(!app.session(|s| s.modified()));
    assert_eq!(app.cx.window_title().as_deref(), Some("notes.docx - Write"));

    // From now on the file has a name.
    app.typed("!");
    app.keys("ctrl-s");
    assert!(text_of(&file).ends_with("Rain!"));
    app.keys("f12");
    let copy = app.folder.at("copy.docx");
    app.choose_new(copy.clone());
    assert_eq!(text_of(&copy), text_of(&file));
    assert_eq!(app.session(|s| s.name()), "copy.docx");
}

#[gpui::test]
fn keys_do_what_they_do_in_word(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("one two three");
    app.keys("ctrl-backspace");
    assert_eq!(app.text(), "one two ");
    app.keys("home shift-ctrl-right");
    assert_eq!(app.chosen(), "one ");
    app.keys("ctrl-x end ctrl-v");
    assert_eq!(app.text(), "two one ");
    app.keys("shift-left shift-left shift-left shift-left delete backspace");
    assert_eq!(app.text(), "two");
    app.keys("ctrl-z ctrl-z");
    assert_eq!(app.text(), "two one ");
    app.keys("ctrl-y");
    assert_eq!(app.text(), "two ");
    app.keys("ctrl-shift-space");
    assert!(app.text().ends_with('\u{a0}'));
    app.keys("enter up end shift-ctrl-home delete");
    assert_eq!(app.text(), "\n");
    // A key without a use does not write anything.
    app.keys("ctrl-= ctrl-0 f7 escape");
    assert_eq!(app.text(), "\n");
}

#[gpui::test]
fn the_mouse_places_the_caret_and_selects(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("First line. Second part here.");
    app.keys("enter");
    app.typed("Next paragraph");
    app.keys("ctrl-home");
    let start = app.caret();
    app.keys("ctrl-right ctrl-right ctrl-right");
    let second = app.caret();
    app.keys("ctrl-end");
    let end = app.caret();
    let none = Modifiers::none();

    app.click(second, MouseButton::Left, 1, none);
    assert_eq!(app.caret(), second);
    app.click(second + point(px(4.0), px(0.0)), MouseButton::Left, 2, none);
    assert_eq!(app.chosen(), "Second");
    app.click(second, MouseButton::Left, 3, none);
    assert_eq!(app.chosen(), "First line. Second part here.\n");
    app.click(second + point(px(4.0), px(0.0)), MouseButton::Left, 1, Modifiers::control());
    assert_eq!(app.chosen(), "Second part here.");
    app.click(start, MouseButton::Left, 1, none);
    app.click(second, MouseButton::Left, 1, Modifiers::shift());
    assert_eq!(app.chosen(), "First line. ");
    // Left of the text whole lines are selected.
    app.click(start - point(px(40.0), px(0.0)), MouseButton::Left, 1, none);
    assert!(app.chosen().starts_with("First line. Second"));
    app.click(start - point(px(40.0), px(0.0)), MouseButton::Left, 3, none);
    assert!(app.chosen().starts_with("First") && app.chosen().ends_with("paragraph"));

    app.cx.simulate_mouse_down(second, MouseButton::Left, none);
    app.cx.simulate_mouse_move(end, MouseButton::Left, none);
    assert_eq!(app.chosen(), "Second part here.\nNext paragraph");
    app.cx.simulate_mouse_up(end, MouseButton::Left, none);
    app.cx.simulate_mouse_move(start, None, none);
    assert_eq!(app.chosen(), "Second part here.\nNext paragraph");
    // Another click with the button for menus keeps the selection, and the menu works with it.
    app.click(end - point(px(20.0), px(0.0)), MouseButton::Right, 1, none);
    app.keys("down");
    app.press("enter");
    assert_eq!(app.text(), "First line. ");
    // The middle button pastes what was selected last.
    app.click(start, MouseButton::Middle, 1, none);
    assert_eq!(app.text(), "Second part here.\nNext paragraphFirst line. ");
}

#[gpui::test]
fn selecting_goes_on_beyond_the_edge_of_the_desk(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    let from = app.caret();
    app.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    app.cx.simulate_mouse_move(from + point(px(0.0), px(3000.0)), MouseButton::Left, Modifiers::none());
    for _ in 0..200 {
        app.cx.executor().advance_clock(Duration::from_millis(17));
        app.cx.run_until_parked();
    }
    assert_eq!(app.view().0, 4);
    app.cx.simulate_mouse_up(from, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn what_is_typed_stays_in_sight(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    let height = app.cx.update(|w, _| w.viewport_size().height);
    for _ in 0..80 {
        app.keys("enter");
        let y = app.caret().y;
        assert!(y > px(150.0) && y < height - px(30.0), "{y:?}");
    }
    assert!(app.view().0 > 0);
}

#[gpui::test]
fn an_input_method_puts_characters_together(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("ab");
    app.keys("left");
    let desk = app.shell.read_with(&app.cx, |s, _| s.desk().unwrap().clone()).unwrap();
    app.cx.update(|w, cx| {
        desk.update(cx, |d, cx| {
            d.replace_and_mark_text_in_range(None, "に", None, w, cx);
            d.replace_and_mark_text_in_range(None, "にほ", Some(1..1), w, cx);
            assert_eq!(d.marked_text_range(w, cx), Some(1..3));
            assert_eq!(d.selected_text_range(true, w, cx).unwrap().range, 2..2);
            assert_eq!(d.text_for_range(1..3, &mut None, w, cx).as_deref(), Some("にほ"));
            d.replace_text_in_range(None, "日本😀", w, cx);
            assert_eq!(d.marked_text_range(w, cx), None);
            assert_eq!(d.selected_text_range(true, w, cx).unwrap().range, 5..5);
        })
    });
    assert_eq!(app.text(), "a日本😀b");
    app.keys("ctrl-z");
    assert_eq!(app.text(), "ab");
}

#[gpui::test]
fn text_with_its_formatting_goes_to_another_window(cx: &mut TestAppContext) {
    let mut app = start(Some(sample()), cx);
    app.keys("ctrl-a ctrl-c");
    let all = app.text();
    let windows = app.cx.windows();
    app.run(Act::New);
    let other = app.cx.windows().into_iter().find(|w| !windows.contains(w)).unwrap();
    let shell = other.downcast::<Shell>().unwrap();
    let mut new = App { cx: VisualTestContext::from_window(other, &app.cx), shell, folder: Folder::new("other") };
    new.keys("ctrl-v");
    assert_eq!(new.text().trim_end(), all.trim_end());
    let styles = |s: &Session| s.snapshot().body().paras().iter().filter(|p| !p.props.is_empty()).count();
    assert!(new.session(styles) > 5);
    // Text only comes without it.
    new.run(Act::Undo);
    new.keys("ctrl-shift-v");
    assert_eq!(new.session(styles), 0);
    assert!(new.text().starts_with(all.lines().next().unwrap()));
}

#[gpui::test]
fn closing_asks_about_what_is_not_saved(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.run(Act::New);
    app.typed("Precious");
    assert!(!app.cx.simulate_close(), "the window must stay");
    assert!(app.question().unwrap().contains("Untitled"));
    // Nothing gets past the question.
    app.keys("ctrl-a delete");
    app.typed("x");
    assert_eq!(app.text(), "Precious");
    app.keys("escape");
    assert_eq!((app.question(), app.windows()), (None, 2));
    app.typed("!");
    assert_eq!(app.text(), "Precious!");

    // The first answer saves.
    app.keys("ctrl-w");
    app.press("enter");
    let file = app.folder.at("kept.docx");
    app.choose_new(file.clone());
    assert_eq!(text_of(&file), "Precious!");
    assert_eq!(app.windows(), 1);
}

#[gpui::test]
fn closing_without_saving(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.run(Act::New);
    app.typed("Rubbish");
    app.keys("ctrl-w tab");
    app.press("enter");
    assert_eq!(app.windows(), 1);
    assert!(!app.cx.did_prompt_for_new_path());
    let left = std::fs::read_dir(app.folder.at("state/recovery")).unwrap().count();
    assert_eq!(left, 1, "only the note of the other window is left");
}

#[gpui::test]
fn a_file_that_another_program_changed_is_not_replaced(cx: &mut TestAppContext) {
    let folder = Folder::new("changed");
    let file = folder.at("report.docx");
    std::fs::copy(sample(), &file).unwrap();
    let mut app = start_in(folder, Some(file.clone()), cx);
    app.typed("Mine ");
    std::fs::write(&file, b"theirs").unwrap();
    app.keys("ctrl-s");
    assert!(app.question().unwrap().contains("report.docx"));
    assert_eq!(std::fs::read(&file).unwrap(), b"theirs");
    app.keys("escape");
    assert!(app.session(|s| s.modified()));
    app.keys("ctrl-s");
    app.run(Act::SaveOver(None, After::Stay));
    assert!(text_of(&file).starts_with("Mine "));
}

#[gpui::test]
fn a_save_that_fails_loses_nothing(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("text");
    app.keys("ctrl-s");
    let nowhere = app.folder.at("missing/folder/file.docx");
    app.choose_new(nowhere);
    assert!(app.question().unwrap().contains("not saved"));
    assert!(app.session(|s| s.modified()));
    app.press("enter");
    let file = app.folder.at("file.docx");
    app.choose_new(file.clone());
    assert_eq!(text_of(&file), "text");
}

#[gpui::test]
fn a_name_without_its_ending_does_not_replace_a_file_in_silence(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    let file = app.folder.at("plan.docx");
    std::fs::write(&file, b"old").unwrap();
    app.typed("new");
    app.keys("ctrl-s");
    let name = app.folder.at("plan");
    app.choose_new(name);
    assert_eq!(app.question().as_deref(), Some("Replace “plan.docx”?"));
    assert_eq!(std::fs::read(&file).unwrap(), b"old");
    app.keys("tab");
    app.press("enter");
    assert_eq!(text_of(&file), "new");
}

#[gpui::test]
fn what_was_not_saved_comes_back_after_a_crash(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("Unsaved thoughts");
    app.cx.executor().advance_clock(Duration::from_secs(21));
    app.cx.run_until_parked();
    // What a program leaves behind that stops now.
    let after = Folder::new("after-crash");
    let to = after.at("state/recovery");
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(app.folder.at("state/recovery")).unwrap().flatten() {
        std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
    }
    // A save makes the copy go away.
    app.keys("ctrl-s");
    let file = app.folder.at("thoughts.docx");
    app.choose_new(file);
    let copies = |f: &Path| {
        let all = std::fs::read_dir(f).unwrap().flatten();
        all.filter(|f| f.path().extension().is_some_and(|e| e == "docx")).count()
    };
    assert_eq!((copies(&app.folder.at("state/recovery")), copies(&to)), (0, 1));

    let mut again = cx.new_app();
    let mut app = start_in(after, None, &mut again);
    app.run(Act::Recover);
    assert_eq!(app.text(), "Unsaved thoughts");
    assert!(app.session(|s| s.modified()));
    // The copy belongs to this window now.
    assert_eq!(copies(&to), 1);
    app.keys("ctrl-w tab");
    app.press("enter");
    assert_eq!(copies(&to), 0);
}

#[gpui::test]
fn the_window_can_be_used_without_a_mouse(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("word");
    app.keys("ctrl-a f6 tab tab");
    let focused = app.cx.update(|w, cx| w.focused(cx).is_some());
    assert!(focused);
    // Leaving the ribbon leads back to the text.
    app.keys("escape");
    app.typed("new");
    assert_eq!(app.text(), "new");
    app.keys("ctrl-a shift-f10 down down");
    app.press("enter");
    app.run(Act::Go(Motion::End, false));
    app.keys("ctrl-v");
    assert_eq!(app.text(), "newnew");
}

#[gpui::test]
fn the_menu_opens_where_the_mouse_is_and_closes_again(cx: &mut TestAppContext) {
    let mut app = start(None, cx);
    app.typed("word");
    let at = app.caret();
    let has_menu = |app: &mut App| app.shell.read_with(&app.cx, |s, _| s.has_menu()).unwrap();
    let none = Modifiers::none();
    app.click(at, MouseButton::Right, 1, none);
    assert!(has_menu(&mut app));
    app.click(at + point(px(-100.0), px(300.0)), MouseButton::Right, 1, none);
    assert!(has_menu(&mut app), "another press opens it elsewhere");
    app.click(at, MouseButton::Left, 1, none);
    assert!(!has_menu(&mut app));
    app.typed("s");
    assert_eq!(app.text(), "words");
    app.keys("shift-f10");
    assert!(has_menu(&mut app));
    app.keys("escape");
    assert!(!has_menu(&mut app));
}
