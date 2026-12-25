//! Compares tables of contents with those that Word kept.
//!
//! `cargo run --release -p write-doc --example tocs -- list.txt`, with one document on each line of the list.
use write_doc::{Document, Pos, format::Formats, refs::Refs, toc};

/// Without what looks the same: a hyphen that holds words together can be a sign or an element.
fn squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").replace('\u{2011}', "-")
}

fn main() {
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (mut tables, mut whole, mut same, mut more, mut less) = (0, 0, 0, 0, 0);
    for path in list.lines() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(d) = Document::open(&bytes) else { continue };
        let snap = d.snapshot();
        let formats = Formats::new(snap);
        let refs = Refs::new(snap, &formats, &|_| None);
        let paras = snap.body().paras();
        for (n, f) in refs.fields().iter().enumerate() {
            let Some(entries) = refs.table(n) else { continue };
            let place = |p: Pos| paras.iter().position(|q| q.id == p.para);
            let (Some(from), Some(to)) = (place(f.result.start), place(f.result.end)) else { continue };
            let mut kept = Vec::new();
            for (i, p) in paras.iter().enumerate().take(to + 1).skip(from) {
                let start = if i == from { f.result.start.at } else { 0 };
                let end = if i == to { f.result.end.at } else { p.len() };
                let page = p.fields().into_iter().find(|f| f.name() == "PAGEREF" && f.range.start >= start);
                let mut text = p.plain_in(start..page.as_ref().map_or(end, |f| f.range.start));
                // A page without a field of its own.
                if let Some((before, last)) = text.rsplit_once('\t')
                    && page.is_none()
                    && last.trim().chars().all(|c| c.is_ascii_digit() || "ivxlc".contains(c))
                {
                    text = before.to_string();
                }
                if !text.trim().is_empty() {
                    kept.push(squeeze(&text));
                }
            }
            let text = |e: &toc::Entry| e.text() + &e.page.clone().map(|p| format!("\t{p}")).unwrap_or_default();
            let ours: Vec<String> = entries.iter().map(|e| squeeze(&text(e))).filter(|t| !t.is_empty()).collect();
            tables += 1;
            if kept == ours {
                whole += 1;
                same += ours.len();
                continue;
            }
            println!("## {path}\t{}\tkept {} ours {}", f.code.trim(), kept.len(), ours.len());
            // Both go in the same order, so what is only in one of them shows with a sign.
            let (mut i, mut j) = (0, 0);
            while i < kept.len() || j < ours.len() {
                if kept.get(i).is_some() && kept.get(i) == ours.get(j) {
                    (i, j, same) = (i + 1, j + 1, same + 1);
                } else if ours.get(j).is_some_and(|o| !kept[i..].contains(o)) {
                    println!("+ {}", ours[j]);
                    (j, more) = (j + 1, more + 1);
                } else {
                    if let Some(k) = kept.get(i) {
                        println!("- {k}");
                    }
                    (i, less) = (i + 1, less + 1);
                }
            }
        }
    }
    eprintln!("{tables} tables, {whole} the same; {same} lines the same, {more} only here, {less} only kept");
}
