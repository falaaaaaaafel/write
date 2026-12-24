//! Files on disk: writing them so that a failure never costs the old version, and noticing when
//! another program changed them.
use crate::{Error, guarded, session_name};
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
        fs::metadata(path).ok().as_ref().map(Stamp::from)
    }

    fn from(m: &fs::Metadata) -> Stamp {
        Stamp(m.modified().ok(), m.len())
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
        guarded(&name.clone(), || self.write(name))
    }

    fn write(self, name: String) -> Result<Saved, Error> {
        let changed = |path: &Path| self.over.is_some_and(|o| Stamp::of(path).is_some_and(|now| now != o));
        if changed(&self.path) {
            return Err(Error::Changed(name));
        }
        // A file can be replaced although nobody may write in it. Its owner may have meant it to stay.
        if self.over.is_some() && fs::metadata(&self.path).is_ok_and(|m| m.permissions().readonly()) {
            return Err(Error::ReadOnly(name));
        }
        let snapshot = self.draft.snapshot().clone();
        let ext = self.path.extension().and_then(|e| e.to_str()).unwrap_or("docx").to_lowercase();
        let bytes = self.draft.save_as(&ext).map_err(Error::Edit)?;
        // Making the file of a long document takes a while, so this is asked again.
        if changed(&self.path) {
            return Err(Error::Changed(name));
        }
        let stamp = replace(&self.path, &bytes, false).map_err(|e| Error::NotSaved(name, e))?;
        Ok(Saved { stamp: Some(stamp), path: self.path, snapshot })
    }
}

/// A new file, and never one that someone else put or linked there before. With `secret`, only the user
/// may read it.
pub(crate) fn new_file(path: &Path, secret: bool) -> io::Result<fs::File> {
    let mut how = fs::OpenOptions::new();
    how.write(true).create_new(true);
    #[cfg(unix)]
    if secret {
        std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    }
    how.open(path)
}

/// Makes a folder that only the user may look into.
pub fn private_folder(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if fs::metadata(path)?.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(())
}

/// Gives a new file what the old one had: who may use it, and whose it is. Tells whether that worked out.
#[cfg(unix)]
fn like_the_old(new: &fs::File, old: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    let owns = |m: &fs::Metadata| (m.uid(), m.gid());
    let mut same = new.metadata().is_ok_and(|m| owns(&m) == owns(old));
    if !same {
        same = std::os::unix::fs::fchown(new, Some(old.uid()), Some(old.gid())).is_ok();
        // The user can often give it to the group, and that is what matters in a shared folder.
        let _ = same || std::os::unix::fs::fchown(new, None, Some(old.gid())).is_ok();
    }
    // This comes last, as a change of the owner takes some of it away.
    let _ = new.set_permissions(old.permissions());
    same && old.nlink() == 1
}

#[cfg(not(unix))]
fn like_the_old(new: &fs::File, old: &fs::Metadata) -> bool {
    let _ = new.set_permissions(old.permissions());
    true
}

/// Puts `bytes` in a file, and tells its version. Until all of them are on disk, the old file stays as
/// it was. With `secret`, only the user may read the file.
pub(crate) fn replace(path: &Path, bytes: &[u8], secret: bool) -> io::Result<Stamp> {
    // What a link points at is replaced, and not the link.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // A long name leaves no room for more.
    let name: String = name.chars().take(40).collect();
    let old = fs::metadata(&path).ok().filter(fs::Metadata::is_file);
    let write = |temp: &Path, mut f: fs::File| -> io::Result<Stamp> {
        f.write_all(bytes)?;
        let same = old.as_ref().is_none_or(|o| like_the_old(&f, o));
        f.sync_all()?;
        if !same {
            // The file belongs to someone else or has a second name, which a new one would not have. The
            // new text is safe on disk while the old one is written over.
            let done = overwrite(&path, |b| put(&path, b), bytes);
            if done.as_ref().is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied) {
                fs::rename(temp, &path)?;
                return Ok(Stamp::from(&f.metadata()?));
            }
            fs::remove_file(temp)?;
            return done;
        }
        fs::rename(temp, &path)?;
        Ok(Stamp::from(&f.metadata()?))
    };
    let mut done = Err(io::ErrorKind::AlreadyExists.into());
    for n in 0..100 {
        let temp = folder.join(format!(".{name}.{}-{n}.tmp", std::process::id()));
        done = match new_file(&temp, secret || old.is_some()) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => Err(e),
            Ok(f) => {
                let done = write(&temp, f);
                if done.is_err() {
                    let _ = fs::remove_file(&temp);
                }
                done
            }
        };
        break;
    }
    match done {
        // In some folders a file may be changed but none may be added.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && old.is_some() => {
            overwrite(&path, |b| put(&path, b), bytes)
        }
        other => other,
    }
}

/// Writes in a file that is there.
fn put(path: &Path, bytes: &[u8]) -> io::Result<fs::File> {
    let mut f = fs::OpenOptions::new().write(true).truncate(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(f)
}

/// Changes what is in a file. If that does not work out, what was in it comes back.
fn overwrite(path: &Path, put: impl Fn(&[u8]) -> io::Result<fs::File>, bytes: &[u8]) -> io::Result<Stamp> {
    let (old, time) = (fs::read(path)?, fs::metadata(path)?.modified());
    let done = put(bytes).and_then(|f| f.metadata());
    if done.is_err()
        && let (Ok(f), Ok(time)) = (put(&old), time)
    {
        // It is the same version as before, so it does not count as changed.
        let _ = f.set_modified(time);
    }
    done.map(|m| Stamp::from(&m))
}

/// The endings of documents that Word opens.
pub const DOCUMENTS: &[&str] = &["docx", "docm", "dotx", "dotm"];

/// The name a file gets when the user gives this one: always one with an ending of its kind, and that is
/// the first of them when there was none.
pub fn with_extension(path: PathBuf, kinds: &[&str]) -> PathBuf {
    let known = |e: &std::ffi::OsStr| kinds.iter().any(|k| e.eq_ignore_ascii_case(k));
    if path.extension().is_some_and(known) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(kinds[0]);
    name.into()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let f = std::env::temp_dir().join(format!("write-file-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&f);
            fs::create_dir_all(&f).unwrap();
            Folder(f)
        }
        fn names(&self) -> Vec<String> {
            let mut all: Vec<_> =
                fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mode(p: &Path) -> u32 {
        fs::metadata(p).unwrap().mode() & 0o777
    }

    #[test]
    fn a_file_keeps_who_may_read_it() {
        let dir = Folder::new("mode");
        let file = dir.0.join("a.docx");
        for m in [0o600, 0o640, 0o664] {
            fs::write(&file, "old").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(m)).unwrap();
            replace(&file, b"new", false).unwrap();
            assert_eq!((fs::read(&file).unwrap(), mode(&file)), (b"new".to_vec(), m));
        }
        let secret = dir.0.join("b.docx");
        replace(&secret, b"new", true).unwrap();
        assert_eq!(mode(&secret), 0o600);
        assert_eq!(dir.names(), ["a.docx", "b.docx"]);
    }

    #[test]
    fn nothing_is_written_through_a_link_that_someone_put_there() {
        let dir = Folder::new("link");
        let (file, other) = (dir.0.join("a.docx"), dir.0.join("other"));
        fs::write(&other, "not yours").unwrap();
        symlink(&other, dir.0.join(format!(".a.docx.{}-0.tmp", std::process::id()))).unwrap();
        replace(&file, b"new", false).unwrap();
        assert_eq!((fs::read(&file).unwrap(), fs::read(&other).unwrap()), (b"new".to_vec(), b"not yours".to_vec()));
        assert!(!fs::symlink_metadata(&file).unwrap().is_symlink());
        // A link that the user opened stays one, and what it leads to is replaced.
        let link = dir.0.join("link.docx");
        symlink(&file, &link).unwrap();
        replace(&link, b"newer", false).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&file).unwrap(), b"newer");
    }

    #[test]
    fn a_name_may_be_as_long_as_the_system_allows() {
        let dir = Folder::new("long");
        let file = dir.0.join(format!("{}.docx", "é".repeat(120)));
        replace(&file, b"new", false).unwrap();
        replace(&file, b"newer", false).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"newer");
    }

    #[test]
    fn a_failed_write_in_place_brings_the_old_file_back() {
        let dir = Folder::new("full");
        let file = dir.0.join("a.docx");
        fs::write(&file, "old").unwrap();
        let before = Stamp::of(&file);
        // The disk is full after the first letter, which leaves room for what was there.
        let full = |b: &[u8]| {
            if b == b"old" { put(&file, b) } else { put(&file, &b[..1]).and(Err(io::ErrorKind::StorageFull.into())) }
        };
        let done = overwrite(&file, full, b"newer");
        assert_eq!(done.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!((fs::read(&file).unwrap(), Stamp::of(&file)), (b"old".to_vec(), before));
        let done = overwrite(&file, |b| put(&file, b), b"new").unwrap();
        assert_eq!((fs::read(&file).unwrap(), Some(done)), (b"new".to_vec(), Stamp::of(&file)));
    }

    #[test]
    fn a_file_keeps_its_owner_and_its_other_names() {
        let dir = Folder::new("owner");
        let file = dir.0.join("a.docx");
        fs::write(&file, "old").unwrap();
        // Only some users may give a file away.
        let given = std::os::unix::fs::chown(&file, Some(12_345), Some(23_456)).is_ok();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o660)).unwrap();
        let stamp = replace(&file, b"new", false).unwrap();
        assert_eq!(Some(stamp), Stamp::of(&file));
        let m = fs::metadata(&file).unwrap();
        assert!(!given || (m.uid(), m.gid()) == (12_345, 23_456));
        assert_eq!(mode(&file), 0o660);
        let twin = dir.0.join("twin.docx");
        fs::hard_link(&file, &twin).unwrap();
        let stamp = replace(&file, b"newer", false).unwrap();
        assert_eq!((fs::read(&twin).unwrap(), Some(stamp)), (b"newer".to_vec(), Stamp::of(&twin)));
        assert_eq!(dir.names(), ["a.docx", "twin.docx"]);
    }
}
