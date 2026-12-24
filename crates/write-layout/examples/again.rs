//! Checks that a layout made after a change is the same as one made from nothing:
//! `again <file.docx>…`. Makes random changes to each document and compares every page.
use std::{collections::hash_map::DefaultHasher, fmt::Write, hash::Hasher, path::Path, time::Instant};
use write_doc::{Document, Pos};
use write_layout::{Engine, Layout, What, fonts::Fonts};

/// Everything on each page, written out.
fn pages(l: &Layout) -> Vec<String> {
    let page = |p: &write_layout::Page| {
        let mut s = format!("{:?} {} {} {:?} {:?}\n", p.size, p.section, p.label, p.body, p.zones);
        for i in &p.items {
            match &i.what {
                What::Text { para, lines, x, y } => {
                    write!(s, "{:?} {:?} {lines:?} at {x} {y} ", i.area, para.para.id).unwrap();
                    for l in &para.lines[lines.clone()] {
                        let clusters: Vec<_> =
                            l.pieces.iter().flat_map(|p| p.items.iter().map(|i| (&i.clusters, i.x))).collect();
                        write!(s, "[{} {} {} {clusters:?}]", l.from, l.top, l.height).unwrap();
                    }
                    let at = &para.shaped.clusters[..para.shaped.label];
                    writeln!(s, " {:?} {}", at.iter().map(|c| c.len).collect::<Vec<_>>(), para.shaped.clusters.len())
                        .unwrap();
                }
                what => writeln!(s, "{:?} {what:?}", i.area).unwrap(),
            }
        }
        s
    };
    l.pages.iter().map(|p| page(p.as_ref())).collect()
}

fn main() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let (mut files, mut wrong) = (0, 0);
    for path in std::env::args().skip(1) {
        let Some(mut d) = std::fs::read(&path).ok().and_then(|b| Document::open(&b).ok()) else { continue };
        let mut e = Engine::new(Fonts::new(&fonts, false));
        let start = Instant::now();
        e.layout(d.snapshot());
        if start.elapsed().as_secs_f32() > 1.5 {
            continue;
        }
        files += 1;
        let mut hash = DefaultHasher::new();
        hash.write(path.as_bytes());
        let mut seed = hash.finish() | 1;
        let mut random = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 8) as usize % n.max(1)
        };
        for step in 0..10 {
            // One change in three is in a header or footer, where there are any.
            let part =
                |s: &&std::sync::Arc<write_doc::model::Story>| s.part.contains("header") || s.part.contains("footer");
            let margins = d.snapshot().stories.iter().filter(part).flat_map(|s| s.paras());
            let margins: Vec<_> = margins.map(|p| (p.id, p.len())).collect();
            let text = || d.snapshot().body().paras().iter().map(|p| (p.id, p.len())).collect::<Vec<_>>();
            let paras = if !margins.is_empty() && random(3) == 0 { margins } else { text() };
            if paras.is_empty() {
                break;
            }
            let n = random(paras.len());
            let (id, len) = paras[n];
            let at = Pos { para: id, at: random(len + 1) };
            let long = "More words that take some room. ".repeat(1 + random(40));
            let what = random(6);
            let _ = match what {
                0 => d.undo().map(|_| ()).map_err(|_| ()),
                1 => d.edit(None, |e| e.split(at).map(|_| None)).map(|_| ()).map_err(|_| ()),
                2 => {
                    let (to, len) = paras[(n + random(4)).min(paras.len() - 1)];
                    d.edit(None, |e| e.delete(at, Pos { para: to, at: len }).map(|_| None)).map(|_| ()).map_err(|_| ())
                }
                3 => d.edit(None, |e| e.insert_text(at, &long, None).map(|_| None)).map(|_| ()).map_err(|_| ()),
                _ => d.edit(None, |e| e.insert_text(at, "x", None).map(|_| None)).map(|_| ()).map_err(|_| ()),
            };
            let (now, new) = (e.layout(d.snapshot()), Engine::new(Fonts::new(&fonts, false)).layout(d.snapshot()));
            let (now, new) = (pages(&now), pages(&new));
            if now != new {
                wrong += 1;
                let page = now.iter().zip(&new).position(|(a, b)| a != b).unwrap_or(now.len().min(new.len()));
                println!("step {step} ({what}), page {page} of {} and {}: {path}", now.len(), new.len());
                if let (Some(a), Some(b)) = (now.get(page), new.get(page))
                    && let Some((a, b)) = a.lines().zip(b.lines()).find(|(a, b)| a != b)
                {
                    let cut = |s: &str| s.chars().take(300).collect::<String>();
                    println!("  now  {}\n  new  {}", cut(a), cut(b));
                }
                break;
            }
        }
    }
    println!("{files} files, {wrong} differ");
    if wrong > 0 {
        std::process::exit(1);
    }
}
