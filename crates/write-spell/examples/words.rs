//! Asks about words: one to a line, and says which are known.
//! `cargo run --release --example words -p write-spell -- id-ID < words.txt`
use std::io::Read;
use write_spell::{Language, Speller};

fn main() {
    let tag = std::env::args().nth(1).unwrap_or("id-ID".into());
    let language = Language::of(&tag).expect("a language that there is a dictionary for");
    let suggest = std::env::args().nth(2).is_some_and(|a| a == "suggest");
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).expect("words");
    let s = Speller::default();
    for w in text.lines() {
        let known = s.check(language, &write_spell::words(w), true).is_empty();
        let better = if known || !suggest { vec![] } else { s.suggest(language, w) };
        println!("{}\t{w}\t{}", if known { "+" } else { "-" }, better.join(", "));
    }
}
