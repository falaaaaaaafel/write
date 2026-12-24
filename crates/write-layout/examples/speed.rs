//! Measures how long opening, laying out and typing take for the given files.
use std::{path::Path, time::Instant};
use write_doc::{Document, Pos};
use write_layout::{Engine, fonts::Fonts};

fn main() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).unwrap();
        let mut last = Instant::now();
        let mut lap = || {
            let t = last.elapsed().as_secs_f32() * 1000.0;
            last = Instant::now();
            t
        };
        let mut d = Document::open(&bytes).unwrap();
        let open = lap();
        let mut e = Engine::new(Fonts::new(&fonts, false));
        let mut l = e.layout(d.snapshot(), None);
        let first = lap();
        let paras = d.snapshot().body().paras().len();
        let mut worst = (0.0f32, 0.0f32);
        let mut sum = (0.0, 0.0);
        let n = 20;
        for k in 0..n {
            let id = d.snapshot().body().paras()[(paras - 1) * k / n].id;
            lap();
            d.edit(None, |e| e.insert_text(Pos { para: id, at: 0 }, "x", None).map(|_| None)).unwrap();
            let a = lap();
            l = e.layout(d.snapshot(), Some(&l));
            let b = lap();
            worst = (worst.0.max(a), worst.1.max(b));
            sum = (sum.0 + a / n as f32, sum.1 + b / n as f32);
        }
        println!(
            "{paras} paragraphs, {} pages: open {open:.0} ms, first layout {first:.0} ms, typing: edit {:.1} (worst {:.1}) + layout {:.1} (worst {:.1}) ms  {}",
            l.pages.len(),
            sum.0,
            worst.0,
            sum.1,
            worst.1,
            &path[path.len().saturating_sub(50)..]
        );
    }
}
