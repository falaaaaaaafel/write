use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use write_doc::{Document, Paper, Snapshot};
use write_layout::{Engine, Layout, fonts::Fonts};

/// Why a document could not be opened or saved, in words for the user.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("“{0}” was not found.")]
    Missing(String),
    #[error("You do not have permission to open “{0}”.")]
    Denied(String),
    #[error("“{0}” could not be read: {1}")]
    Unreadable(String, std::io::Error),
    #[error("“{0}” could not be opened. {1}")]
    Damaged(String, write_doc::Error),
}

pub struct Session {
    doc: Document,
    engine: Engine,
    layout: Arc<Layout>,
    path: Option<PathBuf>,
}

/// The name of a file without its folder.
pub fn session_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

impl Session {
    pub fn open(path: &Path, fonts: Fonts) -> Result<Session, Error> {
        let name = session_name(path);
        let bytes = std::fs::read(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Error::Missing(name.clone()),
            std::io::ErrorKind::PermissionDenied => Error::Denied(name.clone()),
            _ => Error::Unreadable(name.clone(), e),
        })?;
        let doc = Document::open(&bytes).map_err(|e| Error::Damaged(name, e))?;
        Ok(Self::start(doc, fonts, Some(path.to_path_buf())))
    }

    /// An empty document.
    pub fn blank(paper: Paper, fonts: Fonts) -> Session {
        Self::start(Document::new(paper), fonts, None)
    }

    fn start(doc: Document, fonts: Fonts, path: Option<PathBuf>) -> Session {
        let mut engine = Engine::new(fonts);
        let layout = Arc::new(engine.layout(doc.snapshot(), None));
        Session { doc, engine, layout, path }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// What to call the document in the window.
    pub fn name(&self) -> String {
        self.path.as_deref().map_or_else(|| "Untitled".into(), session_name)
    }

    pub fn snapshot(&self) -> &Arc<Snapshot> {
        self.doc.snapshot()
    }

    pub fn layout(&self) -> &Arc<Layout> {
        &self.layout
    }

    pub fn fonts(&self) -> &Fonts {
        &self.engine.fonts
    }

    /// The bytes of an image or another file inside the document.
    pub fn file(&self, part: &str) -> Option<Arc<[u8]>> {
        self.doc.package().get(part).cloned()
    }

    /// Words in the text. Counts like Word: what stands between spaces is a word.
    pub fn words(&self) -> usize {
        self.snapshot().body().paras().iter().map(|p| p.plain().split_whitespace().count()).sum()
    }
}
