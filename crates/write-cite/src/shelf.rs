//! The styles and languages that come with the program, from the Citation Style Language project
//! (<https://citationstyles.org/>). See `data/README.md` for their licence and how the file with them is made.
//!
//! The file has a table of what there is, and then blocks with the texts. A block has many of them, as they are much
//! alike, but not all, as only one is asked for at a time.
use crate::{About, Fault, Locale, Style, Way};
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

static FILE: &[u8] = include_bytes!("../data/styles.bin");

/// What the names of the styles begin with, when they are written in full.
const HOME: &str = "http://www.zotero.org/styles/";

/// Where a text stands: its block, and which bytes of it.
#[derive(Clone, Copy, Debug)]
struct Spot {
    block: usize,
    from: usize,
    long: usize,
}

/// A style that comes with the program.
#[derive(Clone, Debug)]
pub struct Known {
    /// The last part of its full name, such as `apa`.
    pub name: &'static str,
    pub title: &'static str,
    /// What it is called for short, such as `APA`, or nothing.
    pub short: &'static str,
    pub way: Way,
    /// The style that this one is the same as, under the name of a journal.
    pub parent: Option<&'static str>,
    /// The language that it is always in, or nothing.
    language: &'static str,
    spot: Option<Spot>,
}

impl Known {
    /// The name that documents have for it.
    pub fn id(&self) -> String {
        format!("{HOME}{}", self.name)
    }
}

/// All that comes with the program.
pub struct Shelf {
    /// By title.
    pub styles: Vec<Known>,
    by_name: HashMap<&'static str, usize>,
    /// Styles that have another name now.
    renamed: HashMap<&'static str, &'static str>,
    languages: HashMap<&'static str, Spot>,
    /// Where the blocks are in the file.
    blocks: Vec<(usize, usize)>,
}

fn unpack(bytes: &[u8]) -> String {
    let mut out = String::new();
    // The file is part of the program, and a test reads all of it.
    brotli_decompressor::Decompressor::new(bytes, 64 << 10).read_to_string(&mut out).expect("the styles are whole");
    out
}

impl Shelf {
    /// The table is read the first time that it is asked for.
    pub fn get() -> &'static Shelf {
        static SHELF: OnceLock<Shelf> = OnceLock::new();
        SHELF.get_or_init(Shelf::read)
    }

    fn read() -> Shelf {
        let (size, rest) = FILE.split_at(4);
        let size = u32::from_le_bytes(size.try_into().expect("four bytes")) as usize;
        let table: &'static str = Box::leak(unpack(&rest[..size]).into_boxed_str());
        let mut out = Shelf {
            styles: Vec::new(),
            by_name: HashMap::new(),
            renamed: HashMap::new(),
            languages: HashMap::new(),
            blocks: Vec::new(),
        };
        let mut at = 4 + size;
        for line in table.lines() {
            let all: Vec<&'static str> = line.split('\t').collect();
            let number = |n: usize| all.get(n).and_then(|s| s.parse::<usize>().ok());
            let spot = |n: usize| Some(Spot { block: number(n)?, from: number(n + 1)?, long: number(n + 2)? });
            match all[..] {
                ["block", _] => {
                    let long = number(1).unwrap_or(0);
                    out.blocks.push((at, at + long));
                    at += long;
                }
                ["language", name, ..] => out.languages.extend(spot(2).map(|s| (name, s))),
                ["renamed", old, new] => _ = out.renamed.insert(old, new),
                ["style", name, title, short, way, language, parent, ..] => {
                    let parent = Some(parent).filter(|p| !p.is_empty());
                    let way = Way::of(way).unwrap_or_default();
                    out.styles.push(Known { name, title, short, way, parent, language, spot: spot(7) });
                }
                _ => {}
            }
        }
        out.by_name = out.styles.iter().enumerate().map(|(n, s)| (s.name, n)).collect();
        out
    }

    fn text(&self, spot: Spot) -> String {
        let (from, to) = self.blocks[spot.block];
        let block = unpack(&FILE[from..to]);
        block[spot.from..spot.from + spot.long].to_string()
    }

    /// Finds a style by its full name or the last part of it, also by a name that it had before.
    pub fn find(&self, id: &str) -> Option<&Known> {
        let name = id.trim_end_matches('/').rsplit('/').next()?;
        let name = name.strip_suffix(".csl").unwrap_or(name);
        let name = self.renamed.get(name).copied().unwrap_or(name);
        self.by_name.get(name).map(|n| &self.styles[*n])
    }

    /// Reads a style. One that goes by the name of a journal is read from the style that it is the same as.
    pub fn style(&self, id: &str) -> Option<Style> {
        let known = self.find(id)?;
        let spot = known.spot.or_else(|| self.find(known.parent?)?.spot)?;
        let mut style = Style::read(&self.text(spot)).ok()?;
        if known.parent.is_some() && !known.language.is_empty() {
            style.speak(known.language);
        }
        Some(style)
    }

    /// Reads a style of the writer's own. It can name one from here that it is the same as.
    pub fn read_own(&self, xml: &str) -> Result<(About, Style), Fault> {
        let about = Style::about_xml(xml)?;
        let style = match Style::read(xml) {
            Err(Fault::NeedsParent(parent)) => {
                let mut style = self.style(&parent).ok_or(Fault::NeedsParent(parent))?;
                if let Some(l) = &about.language {
                    style.speak(l);
                }
                style
            }
            other => other?,
        };
        if about.id.is_empty() {
            return Err(Fault::NoId);
        }
        Ok((about, style))
    }

    /// The languages that there are words for, such as `id-ID`.
    pub fn languages(&self) -> Vec<&'static str> {
        let mut all: Vec<&'static str> = self.languages.keys().copied().collect();
        all.sort_unstable();
        all
    }

    /// The words for a style in its own language, or else in this one.
    pub fn locale(&self, style: &Style, language: &str) -> Locale {
        let own = style.about().language;
        Locale::of(style, own.as_deref().unwrap_or(language), &|l| self.languages.get(l).map(|s| self.text(*s)))
    }
}
