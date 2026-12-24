//! What the user chose about Write itself and not about a document. Kept as one short line for each.
use crate::file::{private_folder, replace};
use std::path::Path;

const FILE: &str = "settings.txt";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settings {
    /// Spaces, tabs, breaks and hidden text show.
    pub signs: bool,
    pub rulers: bool,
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
                _ => {}
            }
        }
        s
    }

    /// Keeps them for the next time. Losing them must never get in the way of writing.
    pub fn keep(&self, folder: Option<&Path>) {
        let on = |b: bool| if b { "on" } else { "off" };
        let text = format!("marks {}\nrulers {}\n", on(self.signs), on(self.rulers));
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
        let other = Settings { signs: true, rulers: true };
        other.keep(Some(dir.path()));
        assert_eq!(Settings::load(Some(dir.path())), other);
        // A file that someone else wrote, or a later version, does no harm.
        std::fs::write(dir.path().join(FILE), "marks\nmarks maybe\ncolour \nnonsense").unwrap();
        assert_eq!(Settings::load(Some(dir.path())), Settings::default());
        assert_eq!(Settings::load(None), Settings::default());
    }
}
