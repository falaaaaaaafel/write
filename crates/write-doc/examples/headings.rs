//! Compares the numbers of headings with those that Word kept in tables of contents.
//!
//! `cargo run --release -p write-doc --example headings -- list.txt`, with one document on each line of the list.
//! What differs is printed: the document, the level, what Word kept and what Write makes of it.
use std::collections::HashMap;
use write_doc::{Document, format::Formats, model::Para};

fn squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn main() {
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (mut docs, mut same, mut differ, mut other) = (0, 0, 0, 0);
    for path in list.lines() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(d) = Document::open(&bytes) else { continue };
        let snap = d.snapshot();
        let paras = snap.body().paras();
        let mut marks: HashMap<String, &std::sync::Arc<Para>> = HashMap::new();
        for p in &paras {
            for (_, r) in p.spans() {
                if let Some(o) = r.obj.as_ref().filter(|o| o.name() == "w:bookmarkStart")
                    && let Some(n) = o.el().and_then(|e| e.attr("w:name").map(str::to_string))
                    && n.starts_with("_Toc")
                {
                    marks.insert(n, p);
                }
            }
        }
        if marks.is_empty() {
            continue;
        }
        let f = Formats::new(snap);
        let labels = f.labels(snap.body());
        let mut seen = 0;
        for p in &paras {
            let Some(name) =
                p.fields().iter().find(|f| f.name() == "PAGEREF").and_then(|f| f.parts().args.first().cloned())
            else {
                continue;
            };
            let Some(h) = marks.get(&name) else { continue };
            if h.id == p.id {
                continue;
            }
            // Lists of figures lead to captions, which have no level.
            let Some(level) = f.para(&h.props, None).outline else { continue };
            let fields = p.fields();
            let page = fields.iter().find(|f| f.name() == "PAGEREF").unwrap();
            let shown = squeeze(&p.plain_in(0..page.range.start));
            let title = squeeze(&h.plain());
            let label = labels.get(&h.id).map(|l| l.text.clone()).unwrap_or_default();
            let want = squeeze(&format!("{label} {title}"));
            seen += 1;
            if title.is_empty() {
                other += 1;
                continue;
            }
            let fold = |s: &str| s.to_lowercase().replace([' ', '\u{a0}'], "");
            if fold(&shown) == fold(&want) {
                same += 1
            } else {
                // Only titles that did not change since are of interest.
                let end = fold(&shown).ends_with(&fold(&title));
                if end {
                    differ += 1;
                    println!("{path}\t{level}\t{shown}\t{want}");
                } else {
                    other += 1
                }
            }
        }
        docs += usize::from(seen > 0);
    }
    eprintln!("{docs} documents, {same} the same, {differ} with another number, {other} with another title");
}
