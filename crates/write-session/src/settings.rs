//! What the user chose about Write itself and not about a document. Kept as one short line for each.
use crate::file::{private_folder, replace};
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
}

impl Settings {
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
                _ => {}
            }
        }
        s
    }

    /// Keeps them for the next time. Losing them must never get in the way of writing.
    pub fn keep(&self, folder: Option<&Path>) {
        let on = |b: bool| if b { "on" } else { "off" };
        let window = WAYS.iter().find(|l| l.1 == self.appearance).map_or("", |l| l.0);
        let size = self.size.map_or("system".into(), |n| n.to_string());
        let pane = self.pane.map_or("usual".into(), |n| n.to_string());
        let lines = [
            ("marks", on(self.signs)),
            ("rulers", on(self.rulers)),
            ("headings", on(self.headings)),
            ("pane", &pane),
            ("window", window),
            ("dark-page", on(self.dark_page)),
            ("size", &size),
        ];
        let text: String = lines.map(|(name, value)| format!("{name} {value}\n")).concat();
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
        };
        other.keep(Some(dir.path()));
        assert_eq!(Settings::load(Some(dir.path())), other);
        // A file that someone else wrote, or a later version, does no harm.
        std::fs::write(dir.path().join(FILE), "marks\nmarks maybe\nwindow blue\nnonsense").unwrap();
        assert_eq!(Settings::load(Some(dir.path())), Settings::default());
        assert_eq!(Settings::load(None), Settings::default());
    }
}
