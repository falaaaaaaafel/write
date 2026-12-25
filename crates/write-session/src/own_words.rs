//! The words that the user added to the dictionary, one on each line of a file.
use crate::file::{private_folder, replace};
use std::{
    collections::BTreeSet,
    io::{Error, ErrorKind},
    path::Path,
};

const FILE: &str = "dictionary.txt";

fn read(folder: &Path) -> Result<BTreeSet<String>, Error> {
    let text = match std::fs::read_to_string(folder.join(FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        text => text?,
    };
    Ok(text.lines().map(str::trim).filter(|w| !w.is_empty()).map(String::from).collect())
}

/// The words that are kept in a folder.
pub fn own_words(folder: Option<&Path>) -> BTreeSet<String> {
    folder.and_then(|f| read(f).ok()).unwrap_or_default()
}

/// Adds words to them and takes others away, whatever another Write did to them in the meantime. A file that cannot
/// be read stays as it is.
pub fn change_own_words(folder: Option<&Path>, add: &[String], remove: &[String]) -> Result<(), Error> {
    let Some(folder) = folder else { return Ok(()) };
    let mut all = read(folder)?;
    all.retain(|w| !remove.contains(w));
    all.extend(add.iter().filter(|w| !w.contains('\n')).cloned());
    let text: String = all.iter().map(|w| format!("{w}\n")).collect();
    private_folder(folder)?;
    replace(&folder.join(FILE), text.as_bytes(), true).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_there_the_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Some(dir.path());
        let kept = || own_words(folder).into_iter().collect::<Vec<_>>();
        assert!(kept().is_empty());
        change_own_words(folder, &["qwzx".into(), "blokjar".into()], &[]).unwrap();
        assert_eq!(kept(), ["blokjar", "qwzx"]);
        // Someone else adds one while this window knows of the first two only.
        std::fs::write(dir.path().join(FILE), "Rohmatun\r\nblokjar\n\n  qwzx \n").unwrap();
        change_own_words(folder, &["snorf".into()], &["qwzx".into()]).unwrap();
        assert_eq!(kept(), ["Rohmatun", "blokjar", "snorf"]);
        change_own_words(None, &["x".into()], &[]).unwrap();
        assert!(own_words(None).is_empty());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, b"caf\xE9\n").unwrap();
        assert!(change_own_words(Some(dir.path()), &["snorf".into()], &[]).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"caf\xE9\n");
    }
}
