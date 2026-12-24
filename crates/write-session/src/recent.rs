//! The files opened last, newest first. Kept as a plain list of paths.
use std::path::{Path, PathBuf};

const MOST: usize = 12;

pub struct Recent {
    store: PathBuf,
    files: Vec<PathBuf>,
}

impl Recent {
    /// Reads the list kept in `folder`.
    pub fn load(folder: &Path) -> Self {
        let store = folder.join("recent.txt");
        let files = std::fs::read_to_string(&store).unwrap_or_default().lines().map(PathBuf::from).collect();
        Recent { store, files }
    }

    /// The files that still exist.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(PathBuf::as_path).filter(|p| p.is_file())
    }

    pub fn add(&mut self, path: &Path) {
        // A name with a line break in it cannot be kept in the list.
        let (Ok(path), true) = (std::path::absolute(path), path.to_str().is_some_and(|p| !p.contains('\n'))) else {
            return;
        };
        self.files.retain(|p| *p != path);
        self.files.insert(0, path);
        self.files.truncate(MOST);
        let text: String = self.files.iter().filter_map(|p| p.to_str()).map(|p| format!("{p}\n")).collect();
        // Losing this list must never get in the way of writing.
        let _ = self.store.parent().map_or(Ok(()), std::fs::create_dir_all);
        let _ = std::fs::write(&self.store, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_doubles_and_missing_files() {
        let dir = std::env::temp_dir().join(format!("write-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |n: &str| {
            let p = dir.join(n);
            std::fs::write(&p, "").unwrap();
            p
        };
        let (a, b) = (file("a.docx"), file("b.docx"));
        let mut r = Recent::load(&dir);
        r.add(&a);
        r.add(&b);
        r.add(&a);
        r.add(&dir.join("gone.docx"));
        let again = Recent::load(&dir);
        assert_eq!(again.files().collect::<Vec<_>>(), [a.as_path(), b.as_path()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
