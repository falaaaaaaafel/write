//! What Write tells about itself, and what it writes down when something goes wrong.
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
use write_app::journal;

#[test]
fn it_says_its_version_without_a_screen() {
    let run = |arg: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_write-app")).arg(arg).env_clear().output().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(run("--version"), format!("Write {}\n", env!("CARGO_PKG_VERSION")));
    assert!(run("--help").contains("Usage: write-app [FILE]..."));
}

#[test]
fn what_went_wrong_is_written_down() {
    let folder = std::env::temp_dir().join(format!("write-journal-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    // A long one makes room for a new one, and the last one is kept.
    fs::write(folder.join("log.txt"), vec![b'x'; 2 << 20]).unwrap();
    journal::begin(&folder);
    log::warn!(target: "write_app::test", "something odd");
    log::debug!(target: "write_app::test", "too much detail");
    log::info!(target: "another_library", "chatter");
    let secret = "Dear Müller, this is between us";
    let caught = std::panic::catch_unwind(|| {
        let end = secret.find('ü').unwrap() + 1;
        secret[..end].len()
    });
    assert!(caught.is_err());
    let text = fs::read_to_string(folder.join("log.txt")).unwrap();
    assert!(text.contains(&format!("Write {} on ", journal::VERSION)), "{text}");
    assert!(text.contains("WARN write_app::test: something odd"));
    assert!(text.contains("PANIC at crates/write-app/tests/journal.rs") || text.contains("tests/journal.rs:"));
    for not in ["too much detail", "chatter", "Müller", "between us"] {
        assert!(!text.contains(not), "{not}: {text}");
    }
    let mode = |name: &str| fs::metadata(folder.join(name)).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode("log.txt"), 0o600);
    assert_eq!(fs::metadata(folder.join("log-before.txt")).unwrap().len(), 2 << 20);
    fs::remove_dir_all(folder).unwrap();
}
