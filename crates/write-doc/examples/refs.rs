use write_doc::{Document, format::Formats, refs::Refs};
fn main() {
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    for path in list.lines() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(d) = Document::open(&bytes) else { continue };
        let snap = d.snapshot();
        let f = Formats::new(snap);
        let refs = Refs::new(snap, &f, &|_| None);
        let name = path.rsplit('/').next().unwrap();
        for (n, field) in refs.fields().iter().enumerate() {
            let code = field.parts();
            if field.result.start.para != field.result.end.para {
                continue;
            }
            // Those in boxes are no paragraphs of the document itself.
            let Some(p) = snap.para(field.range.start.para) else { continue };
            let stored = if field.result.start.para == p.id {
                p.plain_in(field.result.start.at..field.result.end.at)
            } else {
                continue;
            };
            if !["SEQ", "REF", "STYLEREF", "NOTEREF"].contains(&code.name.as_str()) {
                continue;
            }
            let ours = refs.text(n);
            let same = ours.as_deref() == Some(&stored);
            println!(
                "{}\t{}\t{:?}\t{:?}\t{}\t{}",
                if same {
                    "same"
                } else if ours.is_none() {
                    "none"
                } else {
                    "DIFF"
                },
                code.name,
                stored,
                ours.unwrap_or_default(),
                field.code.trim(),
                name
            );
        }
    }
}
