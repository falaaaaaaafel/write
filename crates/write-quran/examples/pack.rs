//! Makes a file small, for `data`: `cargo run --release --example pack -p write-quran -- <file> <file to write>`
use std::io::Write as _;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(from), Some(to)) = (args.next(), args.next()) else { panic!("which file, and where to?") };
    let text = std::fs::read(from).expect("a file that can be read");
    let mut out = Vec::new();
    brotli::CompressorWriter::new(&mut out, 64 << 10, 11, 22).write_all(&text).expect("room in memory");
    std::fs::write(to, &out).expect("a place to write to");
    println!("{} bytes of {}", out.len(), text.len());
}
