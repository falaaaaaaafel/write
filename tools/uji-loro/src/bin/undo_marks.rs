//! Smallest case for formatting lost by undo.
use loro::*;
fn show(t: &LoroText) -> String { format!("{:?}", t.to_delta()) }
fn main() {
    for n in 1..5 {
        let doc = LoroDoc::new();
        doc.config_default_text_style(Some(StyleConfig { expand: ExpandType::None }));
        let t = doc.get_text("t");
        t.insert(0, "second").unwrap();
        t.mark(0..6, "i", "x").unwrap();
        doc.commit();
        let mut u = UndoManager::new(&doc);
        u.set_merge_interval(0);
        // step 1: typed at the start, same formatting
        t.insert(0, "e").unwrap();
        t.mark(0..1, "i", "x").unwrap();
        doc.commit();
        // step 2: the old text goes
        t.delete(1, 6).unwrap();
        doc.commit();
        for _ in 0..n { t.insert(0, "a").unwrap(); t.mark(0..1, "i", "x").unwrap(); doc.commit(); }
        for k in 0..n + 2 { u.undo().unwrap(); println!("  undo {k}: {}", show(&t)); }
        println!("{n} typed after: {}", show(&t));
    }
}
