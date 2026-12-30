//! What the user chose about Write itself and not about a document. Kept as one short line for each.
use crate::{
    Captioned, Quoting,
    file::{private_folder, replace},
};
use std::path::Path;

const FILE: &str = "settings.txt";

/// Whether the window is dark.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Appearance {
    /// As the desktop is.
    #[default]
    System,
    Light,
    Dark,
}

const WAYS: [(&str, Appearance); 3] =
    [("system", Appearance::System), ("light", Appearance::Light), ("dark", Appearance::Dark)];

/// The caption that everything new of a kind gets by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoCaption {
    pub label: String,
    /// It stands above and not below.
    pub above: bool,
}

impl AutoCaption {
    fn read(value: &str) -> Option<AutoCaption> {
        let (place, label) = value.split_once(' ')?;
        let above = [("above", true), ("below", false)].iter().find(|p| p.0 == place)?.1;
        Some(AutoCaption { label: label.into(), above })
    }

    fn write(&self) -> String {
        format!("{} {}", if self.above { "above" } else { "below" }, self.label)
    }
}

/// How Write looks for mistakes in the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checking {
    /// They get a mark while the text is written.
    pub marks: bool,
    /// Text that is plainly in another language than it says is read in that one.
    pub guess: bool,
}

impl Default for Checking {
    fn default() -> Self {
        Checking { marks: true, guess: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Spaces, tabs, breaks and hidden text show.
    pub signs: bool,
    pub rulers: bool,
    /// The pane has the headings, and not the pages.
    pub headings: bool,
    /// How wide the pane is, in lengths of a window that is not made larger. Without it, as it is at first.
    pub pane: Option<u16>,
    pub appearance: Appearance,
    /// The pages are dark too while the window is.
    pub dark_page: bool,
    /// How large the words and buttons of the window are, in percent. Without it, as the desktop has them.
    pub size: Option<u16>,
    pub picture_caption: Option<AutoCaption>,
    pub table_caption: Option<AutoCaption>,
    /// The labels that captions got, with what they were for. The last one comes first.
    pub labels: Vec<(Captioned, String)>,
    pub checking: Checking,
    /// How verses were put into a text the last time.
    pub quoting: Quoting,
}

const THINGS: [(&str, Captioned); 3] =
    [("picture", Captioned::Picture), ("table", Captioned::Table), ("text", Captioned::Text)];

/// How many labels are kept.
const LABELS: usize = 12;

impl Settings {
    /// Keeps a label that something got, to offer it again. Tells whether that is new.
    pub fn use_label(&mut self, what: Captioned, label: &str) -> bool {
        let new = (what, label.trim().to_string());
        if new.1.is_empty() || new.1.contains('\n') || self.labels.first() == Some(&new) {
            return false;
        }
        self.labels.retain(|l| *l != new);
        self.labels.insert(0, new);
        self.labels.truncate(LABELS);
        true
    }

    /// Reads what was kept in a folder. What is missing or makes no sense is as it is at first.
    pub fn load(folder: Option<&Path>) -> Settings {
        let text = folder.and_then(|f| std::fs::read_to_string(f.join(FILE)).ok()).unwrap_or_default();
        let mut s = Settings::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once(' ')) {
            match (name, value) {
                ("marks", v) => s.signs = v == "on",
                ("rulers", v) => s.rulers = v == "on",
                ("headings", v) => s.headings = v == "on",
                ("pane", v) => s.pane = v.parse().ok(),
                ("window", v) => s.appearance = WAYS.iter().find(|l| l.0 == v).map_or(Appearance::System, |l| l.1),
                ("dark-page", v) => s.dark_page = v == "on",
                ("size", v) => s.size = v.parse().ok(),
                ("picture-caption", v) => s.picture_caption = AutoCaption::read(v),
                ("table-caption", v) => s.table_caption = AutoCaption::read(v),
                ("mark-mistakes", v) => s.checking.marks = v != "off",
                ("guess-language", v) => s.checking.guess = v != "off",
                ("verses", v) => s.quoting = Quoting::read(v).unwrap_or_default(),
                ("label", v) => s.labels.extend(v.split_once(' ').and_then(|(what, label)| {
                    let what = THINGS.iter().find(|t| t.0 == what)?.1;
                    (!label.trim().is_empty()).then(|| (what, label.into()))
                })),
                _ => {}
            }
        }
        s.labels.truncate(LABELS);
        s
    }

    /// Keeps them for the next time. Losing them must never get in the way of writing.
    pub fn keep(&self, folder: Option<&Path>) {
        let on = |b: bool| if b { "on" } else { "off" };
        let window = WAYS.iter().find(|l| l.1 == self.appearance).map_or("", |l| l.0);
        let size = self.size.map_or("system".into(), |n| n.to_string());
        let pane = self.pane.map_or("usual".into(), |n| n.to_string());
        let caption = |c: &Option<AutoCaption>| c.as_ref().map_or("none".into(), AutoCaption::write);
        let lines = [
            ("marks", on(self.signs)),
            ("rulers", on(self.rulers)),
            ("headings", on(self.headings)),
            ("pane", &pane),
            ("window", window),
            ("dark-page", on(self.dark_page)),
            ("size", &size),
            ("picture-caption", &caption(&self.picture_caption)),
            ("table-caption", &caption(&self.table_caption)),
            ("mark-mistakes", on(self.checking.marks)),
            ("guess-language", on(self.checking.guess)),
            ("verses", &self.quoting.write()),
        ];
        let mut text: String = lines.map(|(name, value)| format!("{name} {value}\n")).concat();
        for (what, label) in &self.labels {
            let what = THINGS.iter().find(|t| t.1 == *what).map_or("", |t| t.0);
            text += &format!("label {what} {label}\n");
        }
        if let Some(f) = folder {
            let _ = private_folder(f);
            let _ = replace(&f.join(FILE), text.as_bytes(), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_the_same_the_next_time() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(Some(dir.path())), Settings::default());
        let other = Settings {
            signs: true,
            rulers: true,
            headings: true,
            pane: Some(320),
            appearance: Appearance::Dark,
            dark_page: true,
            size: Some(125),
            picture_caption: Some(AutoCaption { label: "Map of the coast".into(), above: false }),
            table_caption: Some(AutoCaption { label: "Tabel".into(), above: true }),
            labels: vec![(Captioned::Table, "Tabel".into()), (Captioned::Picture, "Map of the coast".into())],
            checking: Checking { marks: false, guess: false },
            quoting: Quoting {
                khat: "Amiri Quran".into(),
                size: 22.5,
                apart: false,
                bismillah: true,
                ..Quoting::default()
            },
        };
        other.keep(Some(dir.path()));
        assert_eq!(Settings::load(Some(dir.path())), other);
        // A file that someone else wrote, or a later version, does no harm.
        let odd =
            "marks\nmarks maybe\nwindow blue\ntable-caption beside Table\nlabel\nlabel table \nlabel chair Leg\nx";
        std::fs::write(dir.path().join(FILE), odd).unwrap();
        assert_eq!(Settings::load(Some(dir.path())), Settings::default());
        assert_eq!(Settings::load(None), Settings::default());
        for odd in
            ["verses apart", "verses apart big Amiri", "verses apart 0 Amiri", "verses apart nan Amiri", "verses a 9 "]
        {
            std::fs::write(dir.path().join(FILE), odd).unwrap();
            assert_eq!(Settings::load(Some(dir.path())), Settings::default(), "{odd}");
        }
    }

    #[test]
    fn the_last_labels_are_known() {
        let mut s = Settings::default();
        (0..20).for_each(|n| assert!(s.use_label(Captioned::Picture, &format!("Map {n}"))));
        assert!(!s.use_label(Captioned::Picture, " Map 19 ") && !s.use_label(Captioned::Text, " "));
        assert!(s.use_label(Captioned::Picture, "Map 12") && s.use_label(Captioned::Table, "Map 12"));
        let first = |n: usize| s.labels.get(n).map(|l| (l.0, l.1.as_str()));
        assert_eq!(first(0), Some((Captioned::Table, "Map 12")));
        assert_eq!(first(1), Some((Captioned::Picture, "Map 12")));
        assert_eq!((first(2), s.labels.len()), (Some((Captioned::Picture, "Map 19")), 12));
    }
}
