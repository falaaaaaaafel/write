//! Compares the mistakes that Write finds with those that Word marked, in documents that Word had read to the end.
//!
//! `cargo run --release -p write-session --example spelling -- list.txt [words]`, with one document on each line.
use std::{collections::BTreeMap, sync::Arc, time::Instant};
use write_doc::Document;
use write_layout::fonts::Fonts;
use write_session::{Proofreading, Session};
use write_spell::Speller;

/// The words that Word marked in the body, in the order of the file.
fn marked(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in xml.split("w:type=\"spellStart\"").skip(1) {
        let part = part.split("w:type=\"spellEnd\"").next().unwrap_or("");
        let text = part.split("<w:t").skip(1).filter(|t| t.starts_with(['>', ' ']));
        out.push(text.filter_map(|t| t.split_once('>')?.1.split_once("</w:t>").map(|t| t.0)).collect());
    }
    out
}

fn main() {
    let fonts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let speller = Arc::new(Speller::default());
    let guess = std::env::args().all(|a| a != "told");
    let (mut files, mut words, mut both, mut ours, mut theirs) = (0, 0, 0, 0, 0);
    let (mut only_ours, mut only_theirs) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
    let mut slowest = (0, String::new());
    for path in list.lines() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let Ok(package) = write_doc::package::Package::read(&bytes) else { continue };
        let text = |name: &str| package.get(name).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        if !text("word/settings.xml").contains("w:spelling=\"clean\"") {
            continue;
        }
        let Ok(d) = Document::open(&bytes) else { continue };
        let mut s = Session::of(d, Fonts::new(&fonts, true));
        s.proofread(Some(Proofreading { speller: speller.clone(), guess }));
        let start = Instant::now();
        let all = s.mistakes();
        let took = start.elapsed().as_millis();
        if took > slowest.0 {
            slowest = (took, path.to_string());
        }
        let body = s.snapshot().body();
        words += body.paras().iter().map(|p| p.plain().split_whitespace().count()).sum::<usize>();
        let inside: std::collections::HashSet<_> = body.paras().iter().map(|p| p.id).collect();
        let mut mine: Vec<String> =
            all.iter().filter(|m| !m.again && inside.contains(&m.from.para)).map(|m| m.word.clone()).collect();
        let word = marked(&text("word/document.xml"));
        files += 1;
        ours += mine.len();
        theirs += word.len();
        for w in word {
            match mine.iter().position(|m| *m == w || w.contains(&**m)) {
                Some(n) => {
                    mine.remove(n);
                    both += 1;
                }
                None => *only_theirs.entry(w).or_default() += 1,
            }
        }
        mine.into_iter().for_each(|w| *only_ours.entry(w).or_default() += 1);
    }
    println!("{files} documents, {words} words: {both} marked by both, {ours} by Write, {theirs} by Word");
    println!("slowest: {} ms, {}", slowest.0, slowest.1);
    if std::env::args().any(|a| a == "words") {
        only_ours.iter().for_each(|(w, n)| println!("W\t{n}\t{w}"));
        only_theirs.iter().for_each(|(w, n)| println!("M\t{n}\t{w}"));
    }
}
