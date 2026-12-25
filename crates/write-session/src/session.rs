use crate::file::{Saved, Saving, Stamp};
use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::Arc,
};
use write_doc::{Document, Draft, Paper, Pos, Selection, Snapshot, model::*};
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
    #[error("“{0}” was changed by another program since it was opened here.")]
    Changed(String),
    #[error("“{0}” is protected against changes.")]
    ReadOnly(String),
    #[error("“{0}” could not be saved: {1}")]
    NotSaved(String, std::io::Error),
    /// Something in Write itself is wrong. It ends what was being done and nothing else.
    #[error("Something went wrong in Write itself while it worked on “{0}”. Your other documents are not affected.")]
    Broken(String),
    #[error("“{0}” is not a picture that Write can read. PNG, JPEG, GIF, BMP, TIFF and WebP files work.")]
    NotPicture(String),
    #[error("“{0}” is damaged or incomplete. Open it in another program and save it again, or choose another picture.")]
    DamagedPicture(String),
    #[error("“{0}” has too many pixels for Write. Make it smaller in another program first.")]
    LargePicture(String),
    #[error("There is already a style called “{0}”. Choose another name.")]
    Named(String),
    #[error("A style needs a name.")]
    NoName,
    #[error("Cells that were merged over several rows are in the way. Split them first.")]
    Merged,
    #[error(
        "There is nothing to sort here. Select paragraphs without a table among them, or put the caret in a list or a table."
    )]
    NothingToSort,
    #[error(
        "There is a part of something in here that goes on elsewhere, such as a table of contents. Select all of it first."
    )]
    HalfField,
    #[error("The number of level {0} is too long. It can have up to 31 characters, with up to 9 numbers in it.")]
    LongNumber(usize),
    #[error("{0}")]
    Edit(write_doc::Error),
    #[error("The PDF could not be made. {0}")]
    Pdf(write_pdf::Error),
}

impl Error {
    /// The same about something that goes by another name.
    fn named(self, name: &str) -> Error {
        let name = name.to_string();
        match self {
            Error::Missing(_) => Error::Missing(name),
            Error::Denied(_) => Error::Denied(name),
            Error::Unreadable(_, e) => Error::Unreadable(name, e),
            Error::Damaged(_, e) => Error::Damaged(name, e),
            Error::Broken(_) => Error::Broken(name),
            other => other,
        }
    }
}

pub struct Session {
    pub(crate) doc: Document,
    engine: Engine,
    pub(crate) layout: Arc<Layout>,
    path: Option<PathBuf>,
    /// What to call a document that has no file.
    title: String,
    /// The file as it was when it was last read or written here.
    stamp: Option<Stamp>,
    /// What is in the file. `None` when that is not what was opened.
    kept: Option<Arc<Snapshot>>,
    words: usize,
    counted: Arc<Snapshot>,
    /// How many words a selection had when that was last asked.
    chosen: RefCell<Option<(usize, Selection, Arc<Snapshot>)>>,

    /// How the selection looked when that was last asked, what was found, and which styles there are.
    pub(crate) seen: RefCell<Option<crate::look::Seen>>,
    pub(crate) hits: RefCell<Option<crate::find::Hits>>,
    pub(crate) choices: RefCell<Option<crate::format::Choices>>,
    pub(crate) table_styles: RefCell<Option<crate::tables::TableStyles>>,
    pub(crate) outline: RefCell<Option<crate::headings::Headings>>,

    pub(crate) selection: Selection,
    /// The page where the caret is. A header shows on many, and is written in on one of them.
    pub(crate) near: usize,
    pub(crate) away: Option<crate::pages::Away>,
    /// The caret is at the end of a wrapped line and not at the start of the next.
    pub(crate) at_end: bool,
    /// How far from the left the caret wants to be while it goes up and down.
    pub(crate) goal: Option<f32>,
    /// What the mouse took hold of when its button went down.
    pub(crate) grab: Option<(crate::Unit, (Pos, Pos))>,
    pub(crate) composed: Option<(Pos, Pos)>,
    /// The formatting for what is typed next, when it was chosen without selecting anything.
    pub(crate) pending: Option<Props>,
    /// Characters typed since the last step for undo began.
    pub(crate) typed: usize,
    pub(crate) was_space: bool,
    pub(crate) last: crate::typing::Step,
}

/// Words in some blocks. Counts like Word: what stands between spaces is a word.
fn words(blocks: &[Block]) -> usize {
    let mut n = 0;
    blocks.iter().for_each(|b| b.each_para(&mut |p| n += p.plain().split_whitespace().count()));
    n
}
/// What a document without a name is called.
const UNNAMED: &str = "Untitled";

/// The name of a file without its folder.
pub fn session_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    let name = session_name(path);
    std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::Missing(name),
        std::io::ErrorKind::PermissionDenied => Error::Denied(name),
        _ => Error::Unreadable(name, e),
    })
}

/// Does something that can fail on a file nobody has thought of, in a way that costs only this one and
/// not everything else that is open.
pub fn guarded<T>(name: &str, f: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(Error::Broken(name.into())))
}

impl Session {
    pub fn open(path: &Path, fonts: Fonts) -> Result<Session, Error> {
        // Another program may replace the file while it is read here. That has to be noticed later.
        let stamp = Stamp::of(path);
        let bytes = read_file(path)?;
        let name = session_name(path);
        guarded(&name.clone(), || {
            let doc = Document::open(&bytes).map_err(|e| Error::Damaged(name, e))?;
            let mut s = Self::start(doc, fonts, Some(path.to_path_buf()));
            s.stamp = stamp;
            Ok(s)
        })
    }

    /// An empty document.
    pub fn blank(paper: Paper, fonts: Fonts) -> Session {
        Self::start(Document::new(paper), fonts, None)
    }

    /// A copy that was left behind when Write stopped all of a sudden. It has no file of its own yet.
    pub fn recover(lost: &crate::Lost, fonts: Fonts) -> Result<Session, Error> {
        // The user knows the document by its own name, and not by that of the copy.
        let mut s = Self::open(&lost.copy, fonts).map_err(|e| e.named(&lost.name))?;
        (s.path, s.stamp, s.kept) = (None, None, None);
        s.title = lost.name.clone();
        Ok(s)
    }

    /// A document that has no file yet.
    pub fn of(doc: Document, fonts: Fonts) -> Session {
        Self::start(doc, fonts, None)
    }

    fn start(doc: Document, fonts: Fonts, path: Option<PathBuf>) -> Session {
        let mut engine = Engine::new(fonts);
        let layout = Arc::new(engine.layout(doc.snapshot()));
        let snapshot = doc.snapshot().clone();
        let nowhere = Selection::caret(Pos { para: NodeId::NONE, at: 0 });
        let mut s = Session {
            doc,
            engine,
            layout,
            stamp: None,
            path,
            title: UNNAMED.into(),
            kept: Some(snapshot.clone()),
            words: words(&snapshot.body().blocks),
            counted: snapshot,
            chosen: RefCell::new(None),
            seen: RefCell::new(None),
            hits: RefCell::new(None),
            choices: RefCell::new(None),
            table_styles: RefCell::new(None),
            outline: RefCell::new(None),
            selection: nowhere,
            near: 0,
            away: None,
            at_end: false,
            goal: None,
            grab: None,
            composed: None,
            pending: None,
            typed: 0,
            was_space: false,
            last: crate::typing::Step::Other,
        };
        s.go_home();
        s
    }

    /// Puts the caret at the start of the text.
    pub(crate) fn go_home(&mut self) {
        let paras = self.snapshot().body().paras();
        let first = paras.iter().find(|p| self.layout.shown(p.id).is_some()).or(paras.first()).map(|p| p.id);
        if let Some(para) = first {
            let at = self.snap(Pos { para, at: 0 });
            self.stand(at, at, false);
        }
    }

    pub(crate) fn reveals(&self) -> bool {
        self.engine.reveals()
    }

    /// Lays out something that is not in the document, with the same fonts.
    pub(crate) fn aside(&mut self, page: &Arc<Snapshot>) -> Layout {
        self.engine.aside(page)
    }

    /// Lays out the document as it is now.
    pub(crate) fn update(&mut self) {
        if Arc::ptr_eq(self.doc.snapshot(), &self.counted) {
            return;
        }
        self.layout = Arc::new(self.engine.layout(self.doc.snapshot()));
        // Only what changed is counted again.
        let (old, new) = (&self.counted.body().blocks, &self.doc.snapshot().body().blocks);
        let head = old.iter().zip(new).take_while(|(a, b)| a.same(b)).count();
        let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a.same(b)).count();
        self.words = self.words + words(&new[head..new.len() - tail]) - words(&old[head..old.len() - tail]);
        self.counted = self.doc.snapshot().clone();
    }

    /// Shows hidden letters, or leaves them out again. That says nothing about the document, and changes
    /// nothing in it.
    pub fn reveal(&mut self, on: bool) {
        if !self.engine.reveal(on) {
            return;
        }
        self.layout = Arc::new(self.engine.layout(self.doc.snapshot()));
        // What was found is only for what showed before.
        (*self.hits.borrow_mut(), *self.seen.borrow_mut()) = (None, None);
        let (anchor, head) = (self.snap(self.selection.anchor), self.snap(self.selection.head));
        self.stand(anchor, head, false);
    }

    /// Whether there is anything that is not in the file.
    pub fn modified(&self) -> bool {
        self.kept.as_ref().is_none_or(|k| !k.same(self.snapshot()))
    }

    /// The kinds of parts of the file that are damaged, see [`Document::unread`].
    pub fn unread(&self) -> &[&'static str] {
        self.doc.unread()
    }

    /// The document as it is now, for a copy elsewhere.
    pub fn draft(&self) -> Draft {
        self.doc.draft()
    }

    /// Prepares to save under a name, or without one in the same file. `None` when there is no file.
    /// With `force`, what another program wrote there since is replaced too.
    pub fn save(&mut self, to: Option<PathBuf>, force: bool) -> Option<Saving> {
        // Undo leads back to what is in the file, and not past it.
        self.doc.break_typing();
        let other = to.as_ref().is_some_and(|t| self.path.as_ref() != Some(t));
        let path = to.or_else(|| self.path.clone())?;
        // The user chose another file knowingly.
        Some(Saving { draft: self.draft(), path, over: self.stamp.filter(|_| !force && !other) })
    }

    /// Takes note of a save.
    pub fn saved(&mut self, s: Saved) {
        (self.path, self.stamp, self.kept) = (Some(s.path), s.stamp, Some(s.snapshot));
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// What to call the document in the window.
    pub fn name(&self) -> String {
        self.path.as_deref().map_or_else(|| self.title.clone(), session_name)
    }

    /// What to call the file when the user chooses where to save. A document without a name is called
    /// by what it begins with.
    pub fn file_name(&self) -> String {
        if self.path.is_some() || self.title != UNNAMED {
            return crate::with_extension(self.name().into(), crate::DOCUMENTS).to_string_lossy().into_owned();
        }
        let first = self.snapshot().body().paras().into_iter().map(|p| p.plain());
        let first = first.into_iter().find(|t| t.chars().any(char::is_alphanumeric)).unwrap_or_default();
        // Some systems do not allow these in the name of a file.
        let allowed = |c: char| !c.is_control() && c != OBJECT && !"/\\:*?\"<>|".contains(c);
        let clean: String = first.chars().map(|c| if allowed(c) { c } else { ' ' }).collect();
        let mut name = String::new();
        for word in clean.split_whitespace() {
            if !name.is_empty() && name.chars().count() + word.chars().count() > 50 {
                break;
            }
            if !name.is_empty() {
                name.push(' ');
            }
            name.extend(word.chars().take(50));
        }
        let name = name.trim_matches(|c: char| ".,;-– ".contains(c));
        format!("{}.docx", if name.is_empty() { UNNAMED } else { name })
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

    /// Words in the text.
    pub fn words(&self) -> usize {
        self.words
    }

    /// Words in what is selected.
    pub fn words_selected(&self) -> usize {
        if !self.any_selected() {
            return 0;
        }
        // This is shown all the time, while the selection seldom changes.
        if let Some((n, selection, snapshot)) = &*self.chosen.borrow()
            && *selection == self.selection
            && Arc::ptr_eq(snapshot, self.snapshot())
        {
            return *n;
        }
        let selected = self.selected();
        let mut n = 0;
        for p in self.snapshot().stories.iter().flat_map(|s| s.paras()) {
            if let Some(r) = selected.get(&p.id) {
                n += p.plain_in(r.start as usize..r.end as usize).split_whitespace().count();
            }
        }
        *self.chosen.borrow_mut() = Some((n, self.selection, self.snapshot().clone()));
        n
    }
}
