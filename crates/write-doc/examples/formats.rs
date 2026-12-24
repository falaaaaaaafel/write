//! Resolves all formatting of every document in a folder, to find files that make it fail.
use std::{panic::catch_unwind, path::PathBuf};
use write_doc::{
    Document,
    format::{Formats, rows_of},
    model::{Block, GroupKind},
};

fn walk(f: &Formats, blocks: &[Block], n: &mut usize) {
    for b in blocks {
        match b {
            Block::Para(p) => {
                let format = f.para(&p.props, None);
                p.runs.iter().for_each(|r| drop(f.run(&format.style, None, &r.props)));
                *n += p.runs.len();
            }
            Block::Group(t) if t.kind == GroupKind::Table => {
                let (format, rows) = (f.table(t), rows_of(t));
                let columns = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
                let mut formats = f.cells(t, &format, (rows.len(), columns));
                for (r, (_, cells)) in rows.iter().enumerate() {
                    for (c, cell) in cells.iter().enumerate() {
                        formats.of(cell, (r, c));
                        walk(f, &cell.kids, n);
                    }
                }
            }
            Block::Group(g) => walk(f, &g.kids, n),
            _ => {}
        }
    }
}

fn main() {
    let files: Vec<PathBuf> = std::fs::read_to_string(std::env::args().nth(1).expect("a list of files"))
        .unwrap()
        .lines()
        .map(Into::into)
        .collect();
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    let (runs, failed): (usize, usize) = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..cores)
            .map(|k| {
                let files = &files;
                s.spawn(move || {
                    let (mut n, mut bad) = (0, 0);
                    for path in files.iter().skip(k).step_by(cores) {
                        let Ok(bytes) = std::fs::read(path) else { continue };
                        let seen = catch_unwind(|| {
                            let Ok(d) = Document::open(&bytes) else { return 0 };
                            let (f, mut n) = (Formats::new(d.snapshot()), 0);
                            for s in d.snapshot().stories.iter() {
                                walk(&f, &s.blocks, &mut n);
                                f.labels(s);
                            }
                            n
                        });
                        match seen {
                            Ok(k) => n += k,
                            Err(_) => {
                                bad += 1;
                                println!("failed: {}", path.display());
                            }
                        }
                    }
                    (n, bad)
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    });
    println!("{} files, {runs} runs, {failed} failed", files.len());
}
