//! Makes the file with the styles and languages that come with the program.
//!
//! `cargo run --release --example pack -p write-cite -- <styles> <locales> crates/write-cite/data/styles.bin`
//!
//! Both folders are the repositories of the Citation Style Language project. Comments, empty space, descriptions,
//! addresses and links are left out. The names of the authors and contributors and the licence stay as they are.
use roxmltree::Node;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use write_cite::Style;

const BLOCK: usize = 2 << 20;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn write(n: Node, out: &mut String) {
    let name = n.tag_name().name();
    let link = name == "link" && !matches!(n.attribute("rel"), Some("self" | "independent-parent"));
    if link || matches!(name, "summary" | "published" | "updated" | "email" | "uri" | "issn" | "eissn" | "issnl") {
        return;
    }
    _ = write!(out, "<{name}");
    if n.parent_element().is_none() {
        _ = write!(out, " xmlns=\"{}\"", n.tag_name().namespace().unwrap_or(""));
    }
    for a in n.attributes() {
        let prefix = if a.namespace().is_some() { "xml:" } else { "" };
        _ = write!(out, " {prefix}{}=\"{}\"", a.name(), escape(a.value()));
    }
    if !n.has_children() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    let holds = n.children().any(|c| c.is_element());
    for c in n.children() {
        if c.is_element() {
            write(c, out);
        } else if c.is_text() && !holds {
            out.push_str(&escape(c.text().unwrap_or("")));
        }
    }
    _ = write!(out, "</{name}>");
}

fn shrunk(path: &Path) -> String {
    let text = std::fs::read_to_string(path).expect("a file that can be read");
    let doc = roxmltree::Document::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = String::new();
    write(doc.root_element(), &mut out);
    out
}

fn files(folder: &Path, end: &str) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).expect("a folder that can be read").flatten().map(|f| f.path());
    let mut all: Vec<PathBuf> = all.filter(|p| p.extension().is_some_and(|e| e == end)).collect();
    all.sort();
    all
}

fn pack(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    brotli::CompressorWriter::new(&mut out, 64 << 10, 11, 24).write_all(text.as_bytes()).expect("room in memory");
    out
}

/// Puts texts into blocks, and says for each where it is.
#[derive(Default)]
struct Blocks {
    full: Vec<String>,
    now: String,
}

impl Blocks {
    fn add(&mut self, text: &str) -> String {
        if self.now.len() > BLOCK {
            self.close();
        }
        let spot = format!("{}\t{}\t{}", self.full.len(), self.now.len(), text.len());
        self.now += text;
        spot
    }

    fn close(&mut self) {
        self.full.push(std::mem::take(&mut self.now));
    }
}

fn main() {
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [styles, locales, to] = &args[..] else { panic!("the folders with the styles and languages, and the file") };
    let mut blocks = Blocks::default();
    let mut table = String::new();
    for f in files(locales, "xml") {
        let Some(name) = f.file_stem().and_then(|s| s.to_str()?.strip_prefix("locales-")) else { continue };
        _ = writeln!(table, "language\t{name}\t{}", blocks.add(&shrunk(&f)));
    }
    blocks.close();
    let mut known = Vec::new();
    for f in files(styles, "csl").into_iter().chain(files(&styles.join("dependent"), "csl")) {
        let text = shrunk(&f);
        let about = Style::about_xml(&text).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let name = f.file_stem().unwrap_or_default().to_string_lossy();
        let last = |id: &str| id.rsplit('/').next().unwrap_or("").to_string();
        assert_eq!(last(&about.id), name, "the name of the file is the name of the style");
        let parent = about.parent.as_deref().map(last).unwrap_or_default();
        let spot = if parent.is_empty() { format!("\t{}", blocks.add(&text)) } else { String::new() };
        let short = about.short.unwrap_or_default();
        let language = about.language.unwrap_or_default();
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let (title, way) = (clean(&about.title), about.way.name());
        known.push((
            title.to_lowercase(),
            format!("style\t{name}\t{title}\t{short}\t{way}\t{language}\t{parent}{spot}"),
        ));
    }
    blocks.close();
    known.sort();
    known.iter().for_each(|(_, line)| _ = writeln!(table, "{line}"));
    let renamed = std::fs::read_to_string(styles.join("renamed-styles.json")).expect("the list of renamed styles");
    let renamed: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&renamed).expect("a list");
    for (old, new) in &renamed {
        _ = writeln!(table, "renamed\t{old}\t{}", new.as_str().unwrap_or(""));
    }
    let packed: Vec<Vec<u8>> = std::thread::scope(|s| {
        let all: Vec<_> = blocks.full.iter().map(|b| s.spawn(|| pack(b))).collect();
        all.into_iter().map(|t| t.join().expect("a packed block")).collect()
    });
    let sizes: String = packed.iter().map(|b| format!("block\t{}\n", b.len())).collect();
    let table = pack(&(sizes + &table));
    let mut out = (table.len() as u32).to_le_bytes().to_vec();
    out.extend(&table);
    packed.iter().for_each(|b| out.extend(b));
    println!(
        "{} styles, {} blocks, {} bytes, of which the table has {}",
        known.len(),
        packed.len(),
        out.len(),
        table.len()
    );
    std::fs::write(to, out).expect("room for the file");
}
