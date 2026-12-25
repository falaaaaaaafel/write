//! Compares indexes and tables of authorities with those that Word kept, with the pages of the layout.
//!
//! `cargo run --release -p write-session --example indexes -- list.txt`, with one document on each line of the list.
use write_doc::{Document, Snapshot};
use write_layout::fonts::Fonts;
use write_session::Session;

/// What each such field shows, a line for each row.
fn rows(snap: &Snapshot) -> Vec<(String, Vec<String>)> {
    let paras = snap.body().paras();
    let place = |id| paras.iter().position(|p| p.id == id);
    let mut out = Vec::new();
    for f in snap.body().fields().into_iter().filter(|f| matches!(f.name().as_str(), "INDEX" | "TOA")) {
        let (Some(from), Some(to)) = (place(f.range.start.para), place(f.range.end.para)) else { continue };
        let row = |n: usize| {
            let start = if n == from { f.result.start.at } else { 0 };
            let end = if n == to { f.result.end.at } else { paras[n].len() };
            paras[n].plain_in(start..end).split_whitespace().collect::<Vec<_>>().join(" ")
        };
        out.push((f.code.trim().to_string(), (from..=to).map(row).filter(|r| !r.is_empty()).collect()));
    }
    out
}

fn main() {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    // Without the pages, which can differ for other reasons.
    let bare = |r: &String| r.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let (mut fields, mut whole, mut all, mut same, mut entries) = (0, 0, 0, 0, 0);
    for path in list.lines() {
        let Ok(d) = std::fs::read(path).map_err(drop).and_then(|b| Document::open(&b).map_err(drop)) else { continue };
        let kept = rows(d.snapshot());
        if kept.is_empty() {
            continue;
        }
        let mut s = Session::of(d, Fonts::new(&fonts, true));
        let start = std::time::Instant::now();
        let done = s.renew();
        let took = start.elapsed().as_millis();
        let ours = rows(s.snapshot());
        for ((code, kept), (_, ours)) in kept.iter().zip(&ours) {
            fields += 1;
            all += kept.len();
            same += kept.iter().filter(|r| ours.contains(r)).count();
            entries += kept.iter().filter(|r| ours.iter().any(|o| bare(o) == bare(r))).count();
            if kept == ours {
                whole += 1;
                continue;
            }
            println!("## {path}\t{code}\tkept {} ours {}\t{took} ms {done:?}", kept.len(), ours.len());
            kept.iter().filter(|r| !ours.contains(r)).for_each(|r| println!("- {r}"));
            ours.iter().filter(|r| !kept.contains(r)).for_each(|r| println!("+ {r}"));
        }
    }
    eprintln!("{fields} fields, {whole} the same; of {all} rows {same} the same, and {entries} but for the pages");
}
