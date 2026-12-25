//! Measures how long writing in a document takes: `speed <file.docx>…`
use std::{path::Path, time::Instant};
use write_layout::fonts::Fonts;
use write_session::{Motion, Proofreading, Session};

fn main() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for file in std::env::args().skip(1) {
        let t = Instant::now();
        let mut s = match Session::open(Path::new(&file), Fonts::new(&fonts, true)) {
            Ok(s) => s,
            Err(e) => {
                println!("{e}");
                continue;
            }
        };
        let paras = s.snapshot().body().paras().len();
        println!("{} pages, {paras} paragraphs, open {:.0?}  {file}", s.layout().pages.len(), t.elapsed());
        s.proofread(Some(Proofreading { speller: Default::default(), guess: true }));
        for what in ["with the dictionaries", "without"] {
            let work = s.proof_work().expect("nothing was read yet");
            let t = Instant::now();
            let read = work.run();
            println!("  spelling, {what}: {:.0?}", t.elapsed());
            if what == "without" {
                s.take_proof(read);
            }
        }
        println!("  {} mistakes", s.mistakes().len());
        let show = |what: &str, mut all: Vec<f64>| {
            if all.is_empty() {
                return;
            }
            all.sort_by(f64::total_cmp);
            let at = |p: usize| all[(all.len() - 1) * p / 100];
            println!("  {what:<22} middle {:6.1} ms   95% {:6.1} ms   worst {:6.1} ms", at(50), at(95), at(100));
        };
        let time = |s: &mut Session, what: &str, n: usize, f: &mut dyn FnMut(&mut Session, usize)| {
            let run = |i: usize| {
                let t = Instant::now();
                f(s, i);
                t.elapsed().as_secs_f64() * 1000.0
            };
            show(what, (0..n).map(run).collect());
        };
        let key = |s: &mut Session, i: usize| {
            let c = if i % 6 == 5 { ' ' } else { 'e' };
            s.input(&c.to_string()).expect("typing works");
            s.mistakes_in(s.selection().head.para);
        };
        time(&mut s, "type at the start", 60, &mut |s, i| key(s, i));
        let mut read = Vec::new();
        for i in 0..60 {
            s.input(if i % 6 == 5 { " " } else { "e" }).expect("typing works");
            let t = Instant::now();
            s.mistakes_in(s.selection().head.para);
            read.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        show("spelling for each key", read);
        for _ in 0..paras / 2 {
            if s.layout().page_of(s.selection().head.para).is_some_and(|p| p * 2 > s.layout().pages.len()) {
                break;
            }
            (0..(paras / 100).max(1)).for_each(|_| s.go(Motion::ParaDown, false));
        }
        time(&mut s, "type in the middle", 60, &mut |s, i| key(s, i));
        time(&mut s, "enter", 12, &mut |s, _| s.enter().expect("enter works"));
        time(&mut s, "backspace", 24, &mut |s, _| s.erase(Motion::Left).expect("erasing works"));
        time(&mut s, "arrow down", 60, &mut |s, _| s.go(Motion::Down, false));
        time(&mut s, "arrow right", 60, &mut |s, _| s.go(Motion::Right, false));
        time(&mut s, "undo", 5, &mut |s, _| s.undo().expect("undo works"));
        time(&mut s, "list of headings", 12, &mut |s, i| {
            key(s, i);
            let t = Instant::now();
            let found = s.headings().len();
            if i == 0 {
                println!("  {found} headings in {:.1?}", t.elapsed());
            }
        });
        let count = s.headings().len();
        time(&mut s, "move a chapter", 6.min(count), &mut |s, i| {
            let to = if i % 2 == 0 { Some(0) } else { None };
            s.move_chapter(if i % 2 == 0 { count - 1 } else { 0 }, to).expect("moving works");
        });
        time(&mut s, "what the tab shows", 12, &mut |s, i| {
            key(s, i);
            let t = Instant::now();
            let _ = (s.contents_here().is_some(), s.captioned().is_some(), s.takes_contents());
            if i == 11 {
                println!("  asked in {:.1?}", t.elapsed());
            }
        });
        let mut fields = Vec::new();
        for i in 0..12 {
            key(&mut s, i);
            let t = Instant::now();
            s.freshen().expect("fields can be brought up to date");
            fields.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        show("bring fields up to date", fields.split_off(1));
        show("the first time", fields);
        time(&mut s, "is it modified", 20, &mut |s, _| assert!(s.modified()));
        time(&mut s, "prepare to save", 5, &mut |s, _| drop(s.draft()));
        time(&mut s, "write the file", 3, &mut |s, _| drop(s.draft().save().expect("saving works")));
    }
}
