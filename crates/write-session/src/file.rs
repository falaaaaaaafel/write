//! Files on disk: writing them so that a failure never costs the old version, and noticing when
//! another program changed them.
use crate::{Error, session_name};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
use write_doc::{Draft, Snapshot};

/// What tells one version of a file from the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp(Option<SystemTime>, u64);

impl Stamp {
    pub fn of(path: &Path) -> Option<Stamp> {
        let m = fs::metadata(path).ok()?;
        Some(Stamp(m.modified().ok(), m.len()))
    }
}

/// A save that has yet to happen. It can run on another thread.
pub struct Saving {
    pub(crate) draft: Draft,
    pub(crate) path: PathBuf,
    /// The version that may be replaced. `None` replaces whatever is there.
    pub(crate) over: Option<Stamp>,
}

/// A save that happened. The session wants to know, see [`crate::Session::saved`].
pub struct Saved {
    pub(crate) path: PathBuf,
    pub(crate) snapshot: Arc<Snapshot>,
    pub(crate) stamp: Option<Stamp>,
}

impl Saving {
    pub fn run(self) -> Result<Saved, Error> {
        let name = session_name(&self.path);
        if let (Some(over), Some(now)) = (self.over, Stamp::of(&self.path))
            && over != now
        {
            return Err(Error::Changed(name));
        }
        let snapshot = self.draft.snapshot().clone();
        let ext = self.path.extension().and_then(|e| e.to_str()).unwrap_or("docx").to_lowercase();
        let bytes = self.draft.save_as(&ext).map_err(Error::Edit)?;
        replace(&self.path, &bytes).map_err(|e| Error::NotSaved(name, e))?;
        Ok(Saved { stamp: Stamp::of(&self.path), path: self.path, snapshot })
    }
}

/// Puts `bytes` in a file. Until all of them are on disk, the old file stays as it was.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // What a link points at is replaced, and not the link.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = folder.join(format!(".{name}.{}.tmp", std::process::id()));
    let write = || -> io::Result<()> {
        let mut f = fs::File::create(&temp)?;
        f.write_all(bytes)?;
        if let Ok(old) = fs::metadata(&path) {
            f.set_permissions(old.permissions())?;
        }
        f.sync_all()?;
        fs::rename(&temp, &path)
    };
    let done = write();
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    match done {
        // In some folders a file may be changed but none may be added.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && path.is_file() => fs::write(&path, bytes),
        other => other,
    }
}

/// The name a file gets when the user gives this one: always one that Word opens.
pub fn with_extension(path: PathBuf) -> PathBuf {
    let known = |e: &std::ffi::OsStr| ["docx", "docm", "dotx", "dotm"].iter().any(|k| e.eq_ignore_ascii_case(k));
    if path.extension().is_some_and(known) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".docx");
    name.into()
}
