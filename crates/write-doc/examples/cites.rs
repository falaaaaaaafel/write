//! Writes the citations of real documents anew and compares them with what Zotero kept.
//!
//! `cargo run --release -p write-doc --example cites -- a.docx b.docx`. A document without a style of its own gets the
//! one that the variable `STYLE` names.
use write_doc::{CiteStyle, Document, InText};

/// What a citation says about its text, and what it shows.
fn told(d: &Document, c: &InText) -> (String, String) {
    let code = &c.field.code;
    let json: serde_json::Value =
        serde_json::from_str(&code[code.find('{').unwrap()..=code.rfind('}').unwrap()]).unwrap();
    let (from, to) = (c.field.result.start, c.field.result.end);
    let shown = d.snapshot().para(from.para).unwrap().plain_in(from.at..to.at);
    (json["properties"]["formattedCitation"].as_str().unwrap_or_default().into(), shown)
}

fn main() {
    for path in std::env::args().skip(1) {
        let mut d = Document::open(&std::fs::read(&path).unwrap()).unwrap();
        if d.snapshot().cite_style().is_none()
            && let Ok(id) = std::env::var("STYLE")
        {
            let style = CiteStyle { id, language: "en-US".into(), notes: None };
            d.edit(None, |e| e.set_cite_style(&style).map(|()| None)).unwrap();
        }
        let list = |d: &Document| {
            let snap = d.snapshot();
            let formats = write_doc::format::Formats::new(snap);
            let is_entry = |p: &&std::sync::Arc<write_doc::model::Para>| {
                formats.info(&formats.style_of(&p.props)).is_some_and(|s| s.name.eq_ignore_ascii_case("bibliography"))
            };
            snap.body().paras().into_iter().filter(is_entry).map(|p| p.plain()).collect::<Vec<_>>()
        };
        let before: Vec<_> = d.snapshot().citations().iter().map(|c| (c.own, told(&d, c))).collect();
        let entries = list(&d);
        d.edit(None, |e| e.renew_citations().map(|_| None)).unwrap();
        let after: Vec<_> = d.snapshot().citations().iter().map(|c| told(&d, c)).collect();
        let own = before.iter().filter(|b| b.0).count();
        let same = before.iter().zip(&after).filter(|(b, a)| !b.0 && b.1 == **a).count();
        println!("{path}\n  {} citations, {own} of the writer's own, {same} the same", before.len());
        for (b, a) in before.iter().zip(&after).filter(|(b, a)| b.1 != **a) {
            println!("  - {:?}\n  + {a:?}", b.1);
        }
        let now = list(&d);
        println!("  {} entries before, {} now", entries.len(), now.len());
        entries.iter().filter(|e| !now.contains(e)).for_each(|e| println!("  - {e}"));
        now.iter().filter(|e| !entries.contains(e)).for_each(|e| println!("  + {e}"));
        if let Ok(to) = std::env::var("SAVE") {
            std::fs::write(to, d.save().unwrap()).unwrap();
        }
    }
}
