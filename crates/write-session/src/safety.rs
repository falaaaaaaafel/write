//! Copies of unsaved work, for when the program or the computer stops all of a sudden.
//!
//! Each open document has a note in the folder that it keeps locked. A note that nobody has locked
//! belongs to a program that ended without closing its document.
use crate::{
    Error,
    file::{new_file, private_folder, replace},
    guarded,
};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    time::SystemTime,
};
use write_doc::Draft;

/// The copy of one open document. It goes only when the user is done with the document: a program that
/// stops for any other reason, even in an orderly way, leaves it behind.
pub struct Safety {
    note: PathBuf,
    copy: PathBuf,
    /// Whether nobody wants a copy any more.
    over: AtomicBool,
    _lock: File,
}

/// A copy that was left behind.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    pub name: String,
    pub copy: PathBuf,
    pub time: SystemTime,
    note: PathBuf,
}

impl Safety {
    pub fn new(folder: &Path, name: &str) -> io::Result<Safety> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        // What is written here may be private, whoever may read the document itself.
        private_folder(folder)?;
        // The time keeps this apart from what an earlier program with the same number left.
        let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let id = format!("{time}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let (note, copy) = (folder.join(format!("{id}.note")), folder.join(format!("{id}.docx")));
        let mut lock = new_file(&note, true)?;
        lock.lock()?;
        lock.write_all(name.as_bytes())?;
        Ok(Safety { note, copy, over: AtomicBool::new(false), _lock: lock })
    }

    /// Keeps a copy of the document as it is now.
    pub fn keep(&self, draft: Draft) -> Result<(), Error> {
        if self.over.load(Ordering::SeqCst) {
            return Ok(());
        }
        guarded("the recovery copy", || {
            let bytes = draft.save().map_err(Error::Edit)?;
            replace(&self.copy, &bytes, true).map(drop).map_err(|e| Error::NotSaved("the recovery copy".into(), e))
        })?;
        // It may have been given up while it was written.
        if self.over.load(Ordering::SeqCst) {
            self.clear();
        }
        Ok(())
    }

    /// Everything is saved, so there is nothing to keep.
    pub fn clear(&self) {
        let _ = fs::remove_file(&self.copy);
    }

    /// The document was closed, saved under another name or thrown away. No copy of it stays.
    pub fn give_up(&self) {
        self.over.store(true, Ordering::SeqCst);
        self.clear();
    }

    /// What was left behind, newest first.
    pub fn lost(folder: &Path) -> Vec<Lost> {
        let mut out = Vec::new();
        for e in fs::read_dir(folder).into_iter().flatten().flatten() {
            let note = e.path();
            if note.extension().is_none_or(|x| x != "note") {
                continue;
            }
            let Ok(mut f) = File::open(&note) else { continue };
            if f.try_lock().is_err() {
                continue;
            }
            let copy = note.with_extension("docx");
            let mut name = String::new();
            let read = f.read_to_string(&mut name);
            match (fs::metadata(&copy).and_then(|m| m.modified()), read) {
                (Ok(time), Ok(_)) => out.push(Lost { name, copy, time, note }),
                // Nothing was unsaved then.
                _ => drop(fs::remove_file(&note)),
            }
        }
        out.sort_by_key(|l| std::cmp::Reverse(l.time));
        out
    }
}

impl Drop for Safety {
    fn drop(&mut self) {
        // A copy that is still there is of work that nobody saved, and the note leads to it.
        if !self.copy.exists() {
            let _ = fs::remove_file(&self.note);
        }
    }
}

impl Lost {
    /// Throws the copy away.
    pub fn discard(&self) -> io::Result<()> {
        fs::remove_file(&self.copy)?;
        fs::remove_file(&self.note)
    }
}
