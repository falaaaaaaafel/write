use crate::file::{Saved, Saving, Stamp};
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::Arc,
};
use write_doc::{Document, Draft, Editor, Moved, NoteKind, Paper, Pos, Selection, Snapshot, model::*};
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
    #[error(
        "Citations can't be put here. Put the caret in the text or in a note, outside any list of contents or sources."
    )]
    NoCitation,
    #[error("Notes can't be put here. Put the caret in the text, outside any list of contents or sources.")]
    NoNote,
    #[error(
        "Write keeps this text up to date, so it can't be edited here. Put the caret outside it, or select all of it."
    )]
    Told,
    #[error(
        "This note is empty. To take it away, right-click it or its mark and choose “Delete {}”.",
        match .0 { NoteKind::Foot => "Footnote", NoteKind::End => "Endnote" }
    )]
    EmptyNote(NoteKind),
    #[error("There is no source in this file. Write reads BibTeX, RIS and CSL-JSON.")]
    NoSources,
    #[error(
        "This document keeps its citations as bookmarks. Switch them to fields in Word first, with the document preferences of Zotero."
    )]
    Bookmarks,
    #[error(
        "The citations here are in the style “{0}”, which Write does not have. Choose another one, or load its style file."
    )]
    NoStyle(String),
    #[error(
        "There is no table with words in this file. Make one with two columns: the words to look for, and the entry for them."
    )]
    NoWords,
    #[error("A header or footer is on many pages, so nothing in it can be marked. Mark it in the text.")]
    NoMark,
    #[error(
        "Lists in this document take in other documents too, which Write does not read, so a new one would not be complete. Take the RD fields out first."
    )]
    OtherFiles,
    #[error("What a list shows comes from the text, so nothing in the list can be marked. Mark it in the text.")]
    MarkInList,
    #[error("The text still cites this source. Take its citations out first.")]
    Cited,
    #[error("{}", stays(.0))]
    Stays(write_doc::Stays),
    #[error("The number of level {0} is too long. It can have up to 31 characters, with up to 9 numbers in it.")]
    LongNumber(usize),
    #[error(
        "The name of a bookmark begins with a letter. After that it can have letters, digits and “_”, up to 40 in all."
    )]
    BookmarkName,
    #[error("A caption needs a label. Choose one, or make a new one.")]
    NoLabel,
    #[error("Type an address, such as example.org, or choose a place in the document.")]
    NoAddress,
    #[error("This caption has no text after its number. Choose something else for the reference to show.")]
    NoCaptionText,
    #[error("{0}")]
    Edit(write_doc::Error),
    #[error("This word is not there any more. Go on to the next one.")]
    NoMistake,
    #[error("The PDF could not be made. {0}")]
    Pdf(write_pdf::Error),
}

fn stays(why: &write_doc::Stays) -> &'static str {
    match why {
        write_doc::Stays::Locked => "This list is locked, so it stays as it is. Delete it and insert a new one.",
        write_doc::Stays::HoldsSection => {
            "A section ends inside this list, so it stays as it is. Take the section break out first."
        }
        write_doc::Stays::OtherFiles => {
            "This list is about other documents too, which Write does not read, so it stays as it is."
        }
    }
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
    pub(crate) table_here: RefCell<Option<crate::listing::TableHere>>,

    /// What looks for mistakes, what it found, and the words that it is to pass over.
    pub(crate) proofreading: Option<crate::spelling::Proofreading>,
    pub(crate) proof: RefCell<crate::spelling::Proof>,
    pub(crate) ignored: crate::spelling::Ignored,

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
    /// The paragraphs that somebody turned, and whether they run from right to left since. Letters typed in them do not
    /// change that.
    pub(crate) led: HashMap<write_doc::model::NodeId, bool>,
    /// The paragraph that was empty when typing began in it.
    pub(crate) begun: Option<write_doc::model::NodeId>,
    /// Characters typed since the last step for undo began.
    pub(crate) typed: usize,
    pub(crate) was_space: bool,
    /// The caret is where something was typed or erased just now.
    pub(crate) writing: bool,
    pub(crate) last: crate::typing::Step,
    /// The kind of thing that the last reference was about, and what it says.
    pub(crate) referred: Option<(write_doc::TargetKind, write_doc::Reference)>,
}

/// Words in some blocks. Counts like Word: what stands between spaces is a word.
fn words(blocks: &[Block]) -> usize {
    let mut n = 0;
    blocks.iter().for_each(|b| b.each_para(&mut |p| n += p.plain().split_whitespace().count()));
    n
}

/// How often fields are brought up to date after one change at most. Page numbers can go back and forth when
/// their length decides what fits on a page.
const ROUNDS: usize = 5;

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

    /// An empty document in the language of a tag such as `id-ID`.
    pub fn blank(paper: Paper, language: &str, fonts: Fonts) -> Session {
        Self::start(Document::new_in(paper, language), fonts, None)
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
            table_here: RefCell::new(None),
            proofreading: None,
            proof: RefCell::default(),
            ignored: Default::default(),
            selection: nowhere,
            near: 0,
            away: None,
            at_end: false,
            goal: None,
            grab: None,
            composed: None,
            pending: None,
            typed: 0,
            led: HashMap::new(),
            begun: None,
            was_space: false,
            writing: false,
            last: crate::typing::Step::Other,
            referred: None,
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

    /// Whether what fields show may be out of date, see [`Self::freshen`].
    pub fn is_stale(&self) -> bool {
        self.composed.is_none() && self.doc.is_stale()
    }

    /// Brings what fields show up to date after a change: the numbers of captions, references and pages. It
    /// counts as part of that change. A document that was only opened stays as it is.
    pub fn freshen(&mut self) -> Result<(), Error> {
        self.freshen_with(None)
    }

    /// The same, and writes all lines of the table of contents at a place anew.
    pub(crate) fn freshen_with(&mut self, mut anew: Option<Pos>) -> Result<(), Error> {
        if !self.is_stale() {
            return Ok(());
        }
        // What is written can move what comes after it to other pages.
        for _ in 0..ROUNDS {
            self.update();
            let layout = self.layout.clone();
            let moved = self.doc.freshen(&layout.formats, &|pos| layout.page_at(pos), anew.take());
            // What failed now fails again. It has another chance after the next change.
            let moved = moved.inspect_err(|_| self.doc.settle()).map_err(Error::Edit)?;
            if moved.is_empty() {
                break;
            }
            self.follow(&moved);
        }
        self.doc.settle();
        self.update();
        if self.snapshot().para(self.selection.head.para).is_none() {
            self.go_home();
        }
        Ok(())
    }

    /// Keeps the caret with its text after fields were brought up to date.
    fn follow(&mut self, moved: &[Moved]) {
        self.selection = Moved::selection(moved, self.selection);
        if let Some((_, (from, to))) = &mut self.grab {
            let held = Moved::selection(moved, Selection { anchor: *from, head: *to });
            (*from, *to) = (held.anchor, held.head);
        }
    }

    /// Runs several changes that are taken back together.
    pub(crate) fn as_one(&mut self, f: impl FnOnce(&mut Session) -> Result<(), Error>) -> Result<(), Error> {
        self.settle_typing();
        let steps = self.doc.steps();
        let done = f(self);
        self.doc.join_steps(steps);
        done
    }

    /// Whether the document asks for its fields to be brought up to date before one works with it.
    pub fn asks_for_update(&self) -> bool {
        self.snapshot().asks_for_update()
    }

    /// Brings what fields show up to date, also when nothing was changed since the document was opened.
    pub fn renew(&mut self) -> Result<(), Error> {
        self.renew_all(None)
    }

    /// Writes the list at the caret anew, so that its lines look as their styles say again.
    pub fn renew_list(&mut self) -> Result<(), Error> {
        self.renew_all(self.list_to_write()?.map(|f| f.range.start))
    }

    fn renew_all(&mut self, table: Option<Pos>) -> Result<(), Error> {
        self.freshen()?;
        self.as_one(|s| {
            if s.asks_for_update() {
                s.around_text(|e, _, _| e.answer_update().map(|()| None))?;
            }
            s.update();
            let layout = s.layout.clone();
            s.around_text(|e, _, moved| {
                *moved = e.freshen(&layout.formats, &|pos| layout.page_at(pos), table)?;
                Ok(None)
            })
        })
    }

    /// Changes something that is not the text at the caret, which stays with its text, or goes to where `f` says.
    /// `f` gets where the selection is, and tells what moved.
    pub(crate) fn around_text(
        &mut self,
        f: impl FnOnce(&mut Editor, Selection, &mut Vec<Moved>) -> write_doc::Result<Option<Selection>>,
    ) -> Result<(), Error> {
        self.beside_text(f)?;
        self.freshen()
    }

    /// The same, but the fields still have to be brought up to date.
    pub(crate) fn beside_text(
        &mut self,
        f: impl FnOnce(&mut Editor, Selection, &mut Vec<Moved>) -> write_doc::Result<Option<Selection>>,
    ) -> Result<(), Error> {
        self.end_composing();
        self.settle_typing();
        let before = self.selection;
        let mut moved = Vec::new();
        let edit = |e: &mut Editor| {
            let to = f(e, before, &mut moved)?;
            Ok(Some(to.unwrap_or_else(|| Moved::selection(&moved, before))))
        };
        let after = self.doc.edit(Some(before), edit).map_err(Error::Edit)?;
        self.follow(&moved);
        self.show(after);
        Ok(())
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
        // What cannot be brought up to date stays as it was. That is no reason to lose the rest.
        _ = self.freshen();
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
