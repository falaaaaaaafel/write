//! A real window without a screen, and hands to use it with.
#![allow(dead_code)]
use gpui::{
    Bounds, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext,
};
use std::path::{Path, PathBuf};
use write_app::{
    act::{self, Act, Do},
    assets,
    desk::Desk,
    files::{OwnFonts, State},
    window::{Shell, open_window},
};
use write_doc::package::Package;
use write_layout::fonts::Fonts;
use write_session::Session;

pub fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/coastal-restoration-handbook.docx")
}

/// A folder for one test, gone with it.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let f = std::env::temp_dir().join(format!("write-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        Folder(f)
    }
    pub fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    /// Writes a new document with this at its start.
    pub fn document(&self, name: &str, body: &str) -> PathBuf {
        let mut p = Package::read(&write_doc::Document::new(write_doc::Paper::A4).save().unwrap()).unwrap();
        let xml = String::from_utf8(p.get("word/document.xml").unwrap().to_vec()).unwrap();
        let from = xml.find("<w:body>").unwrap() + 8;
        p.set("word/document.xml", format!("{}{body}{}", &xml[..from], &xml[from..]).into_bytes());
        std::fs::write(self.at(name), p.write().unwrap()).unwrap();
        self.at(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct App {
    pub shell: gpui::WindowHandle<Shell>,
    pub cx: VisualTestContext,
    pub folder: Folder,
}

pub fn start(file: Option<PathBuf>, cx: &mut TestAppContext) -> App {
    let name = std::thread::current().name().unwrap_or("test").to_string();
    start_in(Folder::new(&name), file, cx)
}

pub fn start_in(folder: Folder, file: Option<PathBuf>, cx: &mut TestAppContext) -> App {
    cx.executor().allow_parking();
    cx.update(|cx| {
        assets::load_fonts(cx);
        act::bind_keys(cx);
        // Everything is at its place at once, as for people who asked for less movement.
        cx.set_reduce_motion(true);
        cx.set_global(State(folder.at("state")));
        cx.set_global(OwnFonts);
    });
    let window = cx.update(|cx| open_window(file, cx));
    let shell = cx.foreground_executor().block_test(window).unwrap();
    let cx = VisualTestContext::from_window(shell.into(), cx);
    cx.run_until_parked();
    App { shell, cx, folder }
}

/// The paragraphs of a file, one on each line.
pub fn text_of(file: &Path) -> String {
    let fonts = Fonts::new(&assets::font_folder(), false);
    lines(&Session::open(file, fonts).unwrap())
}

pub fn lines(s: &Session) -> String {
    let paras = s.snapshot().body().paras();
    paras.iter().map(|p| p.plain().to_string()).collect::<Vec<_>>().join("\n")
}

impl App {
    pub fn run(&mut self, act: Act) {
        self.cx.dispatch_action(Do(act));
        self.cx.run_until_parked();
    }
    pub fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }
    /// Presses a button that has the focus.
    pub fn press(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        let down = KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false };
        self.cx.simulate_event(down);
        self.cx.simulate_event(KeyUpEvent { keystroke });
    }
    pub fn typed(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }
    pub fn desk<T>(&mut self, f: impl FnOnce(&Desk) -> T) -> T {
        self.shell.read_with(&self.cx, |s, cx| f(s.desk().expect("a document is open").read(cx))).unwrap()
    }
    pub fn session<T>(&mut self, f: impl FnOnce(&Session) -> T) -> T {
        self.desk(|d| f(&d.session().borrow()))
    }
    pub fn text(&mut self) -> String {
        self.session(lines)
    }
    /// The selected text.
    pub fn chosen(&mut self) -> String {
        self.session(|s| s.copy().map(|c| c.text().to_string()).unwrap_or_default())
    }
    /// The page that is looked at and the scale.
    pub fn view(&mut self) -> (usize, f32) {
        self.desk(|d| (d.current(), d.scale()))
    }
    /// Where the caret is in the window.
    pub fn caret(&mut self) -> Point<Pixels> {
        self.desk(|d| d.caret_bounds().expect("there is a caret").center())
    }
    pub fn click(&mut self, at: Point<Pixels>, button: MouseButton, count: usize, modifiers: Modifiers) {
        let down = MouseDownEvent { position: at, button, modifiers, click_count: count, first_mouse: false };
        self.cx.simulate_event(down);
        self.cx.simulate_event(MouseUpEvent { position: at, button, modifiers, click_count: count });
    }
    pub fn problem(&mut self) -> Option<String> {
        self.shell.read_with(&self.cx, |s, _| s.problem().map(|p| p.to_string())).unwrap()
    }
    pub fn notice(&mut self) -> Option<String> {
        self.shell.read_with(&self.cx, |s, _| s.notice().map(|p| p.to_string())).unwrap()
    }
    pub fn question(&mut self) -> Option<String> {
        self.shell.read_with(&self.cx, |s, _| s.question().map(|p| p.to_string())).unwrap()
    }
    pub fn choose_new(&mut self, file: PathBuf) {
        assert!(self.cx.did_prompt_for_new_path());
        self.cx.simulate_new_path_selection(|_| Some(file));
        self.cx.run_until_parked();
    }
    /// What a part of the window says to a screen reader.
    pub fn says(&mut self, id: &str) -> Option<String> {
        self.aria(id, "label")
    }
    /// What it tells about that part besides its name.
    pub fn told(&mut self, id: &str) -> Option<String> {
        self.aria(id, "description")
    }
    fn aria(&mut self, id: &str, what: &str) -> Option<String> {
        let ids = [format!("Name(\"{id}\")"), format!("Integer({id})")];
        let tree = self.tree();
        let mut nodes = tree["nodes"].as_object().unwrap().values();
        let node = nodes.find(|n| n["element_id"].as_str().is_some_and(|own| ids.iter().any(|i| i == own)))?;
        Some(node["aria"][what].as_str().unwrap_or_default().to_string())
    }
    /// The window as a screen reader gets it.
    pub fn tree(&mut self) -> serde_json::Value {
        self.cx.simulate_accessibility_activation();
        self.cx.run_until_parked();
        let tree = self.cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            w.debug_a11y_tree_json().unwrap()
        });
        serde_json::from_str(&tree).unwrap()
    }
    /// Makes the window wide enough for all groups of a tab. Letters are wider here than they are on a screen.
    pub fn widen(&mut self) {
        self.cx.simulate_resize(gpui::size(gpui::px(2400.0), gpui::px(1300.0)));
        self.cx.run_until_parked();
    }
    pub fn windows(&self) -> usize {
        self.cx.windows().len()
    }
    /// Clicks on something that shows, by its name.
    pub fn tap(&mut self, name: &'static str) {
        let b = self.place(name);
        self.cx.simulate_click(b.center(), Modifiers::none());
        self.cx.run_until_parked();
    }
    /// Where something is that shows, by its name.
    pub fn place(&mut self, name: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(name).unwrap_or_else(|| panic!("there is no “{name}” in the window"))
    }
    pub fn shows(&mut self, name: &'static str) -> bool {
        self.cx.debug_bounds(name).is_some()
    }
    /// The text as it is in the saved file, one paragraph after the other and without prefixes.
    pub fn xml(&mut self) -> String {
        let xml = self.part("word/document.xml");
        let body = &xml[xml.find("<w:body>").unwrap() + 8..xml.rfind("<w:sectPr").unwrap()];
        body.replace("w:", "").replace(" xml:space=\"preserve\"", "")
    }
    /// A part of the saved file.
    pub fn part(&mut self, name: &str) -> String {
        let file = self.session(|s| s.draft().save().unwrap());
        String::from_utf8(Package::read(&file).unwrap().get(name).unwrap().to_vec()).unwrap()
    }
}
