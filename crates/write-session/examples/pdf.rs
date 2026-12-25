//! Makes a PDF file of each `.docx` on standard input, one path on each line.
//!
//! `pdf <folder for the files, or -> [archive]`. Prints a line for each one that fails, was made slowly,
//! or could not be made as it was wanted, and how many went well. A file that cannot be opened is named too.
use std::{
    io::BufRead,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Instant,
};
use write_layout::fonts::Fonts;
use write_session::{PdfWishes, Session};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().filter(|a| *a != "-").map(PathBuf::from);
    let archive = args.get(1).is_some_and(|a| a == "archive");
    let files: Vec<String> = std::io::stdin().lock().lines().map_while(Result::ok).collect();
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let (next, good, closed, bad) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(0));
    let one = |n: usize, file: &str, fonts: Fonts| {
        let mut s = match Session::open(Path::new(file), fonts) {
            Ok(s) => s,
            Err(e) => {
                closed.fetch_add(1, Relaxed);
                return println!("NOT OPENED {file}: {e}");
            }
        };
        let begun = Instant::now();
        let wishes = PdfWishes { archive, ..Default::default() };
        let made = match s.pdf(wishes).make() {
            Ok(m) => m,
            Err(e) => {
                *bad.lock().unwrap() += 1;
                return println!("FAILED {file}: {e}");
            }
        };
        let took = begun.elapsed().as_secs_f32();
        good.fetch_add(1, Relaxed);
        if took > 2.0 {
            println!("SLOW {file}: {took:.1} s for {} pages, {} bytes", s.layout().pages.len(), made.bytes.len());
        }
        made.not_archive.iter().for_each(|why| println!("NOT ARCHIVE {file}: {why}"));
        if !made.left_out.is_empty() {
            println!("LEFT OUT {file}: {}", made.left_out.join(", "));
        }
        if let Some(f) = &folder {
            let name = Path::new(file).file_stem().unwrap_or_default().to_string_lossy();
            std::fs::write(f.join(format!("{n:05}-{name}.pdf")), made.bytes).unwrap();
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            scope.spawn(|| {
                while let Some((n, file)) = Some(next.fetch_add(1, Relaxed)).and_then(|n| Some((n, files.get(n)?))) {
                    one(n, file, Fonts::new(&fonts, false));
                }
            });
        }
    });
    println!("{} good, {} bad, {} not opened", good.into_inner(), bad.into_inner().unwrap(), closed.into_inner());
}
