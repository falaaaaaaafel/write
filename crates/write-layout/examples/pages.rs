//! Lays out documents and writes down where every piece of text went, for comparing with other
//! programs.
//!
//! `cargo run --release --example pages -p write-layout -- <list of files> <folder for results>`
use std::{fmt::Write, panic::catch_unwind, path::PathBuf, time::Instant};
use write_doc::Document;
use write_layout::{Engine, What, fonts::Fonts, shape::Kind};

fn report(bytes: &[u8], fonts: &std::path::Path) -> Option<String> {
    let d = Document::open(bytes).ok()?;
    let mut e = Engine::new(Fonts::new(fonts, false));
    let l = e.layout(d.snapshot());
    let mut out = String::new();
    if l.stuck > 0 {
        out.push_str("stuck\n");
    }
    for p in &l.pages {
        writeln!(out, "P\t{:.1}\t{:.1}", p.size.0, p.size.1).unwrap();
        for i in &p.items {
            let What::Text { para, lines, x, y } = &i.what else { continue };
            let text: Vec<char> = para.para.text.chars().collect();
            for line in &para.lines[lines.clone()] {
                for item in line.pieces.iter().flat_map(|p| &p.items) {
                    let (mut s, mut size, mut face) = (String::new(), 0.0, None);
                    let (mut end, mut width) = (0.0, 0.0);
                    let mut start = None;
                    for c in item.clusters.clone() {
                        let k = &para.shaped.clusters[c];
                        let look = &para.shaped.looks[usize::from(k.look)];
                        let at = width;
                        width += para.advance(item, c);
                        if k.kind != Kind::Text {
                            s.push(' ');
                            continue;
                        }
                        start.get_or_insert(at);
                        end = width;
                        size = look.size;
                        face = Some(look.face);
                        if c < para.shaped.label {
                            s.push('\u{2022}');
                        } else if let Ok(i) = para.shaped.stands.binary_search_by_key(&k.at, |t| t.0) {
                            // Letters of something worked out all have the same place in the text.
                            let same = |c: &&write_layout::shape::Cluster| c.at == k.at;
                            let nth = para.shaped.clusters[para.shaped.label..c].iter().rev().take_while(same).count();
                            s.extend(para.shaped.stands[i].1.chars().nth(nth));
                        } else {
                            s.extend(&text[k.at as usize..k.at as usize + usize::from(k.len)]);
                        }
                    }
                    let Some(face) = face else { continue };
                    let base = y + line.top + line.base;
                    let left = x + item.x + start.unwrap_or(0.0);
                    let name = &e.fonts.face(face).family;
                    let s = s.replace(['\t', '\n'], " ");
                    writeln!(out, "T\t{left:.2}\t{base:.2}\t{:.2}\t{size:.2}\t{name}\t{s}", x + item.x + end).unwrap();
                }
            }
        }
    }
    Some(out)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let list = args.next().expect("a list of files");
    let folder = PathBuf::from(args.next().expect("a folder for results"));
    let write = args.next().is_none_or(|a| a != "--check");
    std::fs::create_dir_all(&folder).unwrap();
    let files: Vec<PathBuf> = std::fs::read_to_string(list).unwrap().lines().map(Into::into).collect();
    let fonts = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts"));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::atomic::AtomicBool::new(false);
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(path) = files.get(n) else { break };
                    let Ok(bytes) = std::fs::read(path) else { continue };
                    if std::env::var_os("TRACE").is_some() {
                        eprintln!("start {}", path.display());
                    }
                    let start = Instant::now();
                    match catch_unwind(|| report(&bytes, &fonts)) {
                        Ok(Some(r)) if write && !r.starts_with("stuck") => {
                            let name: Vec<_> = path.components().rev().skip(1).take(2).collect();
                            let name =
                                format!("{}__{}.tsv", name[1].as_os_str().display(), name[0].as_os_str().display());
                            std::fs::write(folder.join(name), r).unwrap();
                        }
                        Ok(Some(r)) if r.starts_with("stuck") => {
                            println!("stuck: {}", path.display());
                            wrong.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        Ok(_) => {}
                        Err(_) => {
                            println!("failed: {}", path.display());
                            wrong.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    let t = start.elapsed().as_secs_f32();
                    if t > 3.0 {
                        println!("slow: {t:.1} s {}", path.display());
                    }
                }
            });
        }
    });
    if wrong.into_inner() {
        std::process::exit(1);
    }
}
