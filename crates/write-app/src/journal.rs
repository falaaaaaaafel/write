//! What went wrong, in a file that can go into a bug report. Nothing of what a document says or how it is
//! called is written there.
use log::{LevelFilter, Log, Metadata, Record};
use std::{
    backtrace::Backtrace,
    fmt::Arguments,
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// When the file is longer than this, a new one begins. The one before is kept.
const LONGEST: u64 = 1 << 20;

struct Journal {
    file: Mutex<File>,
    /// Up to where things are written that Write itself says. Of others only errors and warnings are.
    own: LevelFilter,
}

impl Log for Journal {
    fn enabled(&self, m: &Metadata) -> bool {
        let most = if m.target().starts_with("write_") { self.own } else { self.own.min(LevelFilter::Warn) };
        m.level() <= most
    }

    fn log(&self, r: &Record) {
        if self.enabled(r.metadata()) {
            self.line(format_args!("{} {}: {}", r.level(), r.target(), r.args()));
        }
    }

    fn flush(&self) {}
}

impl Journal {
    fn line(&self, text: Arguments) {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        // A journal that cannot be written must not get in the way.
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = file.write_all(format!("{} {text}\n", clock(now)).as_bytes());
        eprintln!("{text}");
    }
}

/// Seconds since 1970 as a date and a time, in UTC.
fn clock(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Years are counted from March, so that the day that leap years add comes last.
    let z = days + 719_468;
    let (era, of_era) = (z / 146_097, z % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

/// A message without what stands between backticks. The language quotes text there that it could not cut,
/// and that can be from a document.
fn discreet(text: &str) -> String {
    let mut parts = text.split('`');
    let mut out = parts.next().unwrap_or_default().to_string();
    while let Some(inside) = parts.next() {
        // Code of Write has names there, and a text of the user rarely looks like one.
        let code = inside.chars().all(|c| c.is_ascii_alphanumeric() || "_:()<>&=! ".contains(c)) && inside.len() < 60;
        out.push_str(&if code { format!("`{inside}`") } else { "`…`".into() });
        out.push_str(parts.next().unwrap_or_default());
    }
    out
}

/// Begins to write the journal in `folder`. `WRITE_LOG` says how much: `error`, `warn`, `info`, `debug`
/// or `trace`.
pub fn begin(folder: &Path) {
    let own = std::env::var("WRITE_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(LevelFilter::Info);
    let path = folder.join("log.txt");
    if write_session::private_folder(folder).is_err() {
        return;
    }
    if fs::metadata(&path).is_ok_and(|m| m.len() > LONGEST) {
        let _ = fs::rename(&path, folder.join("log-before.txt"));
    }
    let mut how = OpenOptions::new();
    how.append(true).create(true);
    // Others on this computer need not know what is done here.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let Ok(file) = how.open(&path) else { return };
    let journal: &'static Journal = Box::leak(Box::new(Journal { file: Mutex::new(file), own }));
    if log::set_logger(journal).is_ok() {
        log::set_max_level(own.max(LevelFilter::Warn));
    }
    log::info!("Write {VERSION} on {} {}", std::env::consts::OS, std::env::consts::ARCH);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let said = info.payload_as_str().unwrap_or("no message");
        let at = info.location().map_or("an unknown place".into(), ToString::to_string);
        let trace = Backtrace::force_capture();
        journal.line(format_args!("PANIC at {at}: {}\nWrite {VERSION}\n{trace}", discreet(said)));
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(clock(0), "1970-01-01 00:00:00Z");
        assert_eq!(clock(951_782_399), "2000-02-28 23:59:59Z");
        assert_eq!(clock(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(clock(1_767_225_599), "2025-12-31 23:59:59Z");
    }

    #[test]
    fn what_a_document_says_stays_out() {
        let cut = "end byte index 2 is not a char boundary; it is inside 'é' (bytes 1..3) of `Dear Müller, the`";
        assert!(!discreet(cut).contains("ller"));
        assert_eq!(discreet("called `Option::unwrap()` on a value"), "called `Option::unwrap()` on a value");
        assert_eq!(discreet("nothing to hide"), "nothing to hide");
    }
}
