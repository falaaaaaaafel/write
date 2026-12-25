//! What the letters on a page stand for, for those who copy, search or hear the text.
use std::ops::Range;
use write_doc::model::{NodeId, OBJECT};
use write_layout::{
    draw::Letter,
    fonts::symbol,
    line::ParaBox,
    shape::{Cluster, Kind, Object, Shaped},
};

/// The text of a paragraph, the way it shows.
#[derive(Default)]
pub struct Says {
    pub para: Option<NodeId>,
    chars: Vec<char>,
    /// The characters that a tab or the end of a line keeps apart from those before them.
    apart: Vec<u32>,
}

/// Whether something keeps words apart without a letter of its own.
fn is_gap(s: &Shaped, c: &Cluster) -> bool {
    match c.kind {
        Kind::Tab | Kind::Break(_) => true,
        Kind::Object(n) => matches!(s.objects[usize::from(n)], Object::Align(..)),
        _ => false,
    }
}

impl Says {
    pub fn of(para: &ParaBox) -> Self {
        let (mut apart, mut gap, mut any) = (vec![], false, false);
        for (n, c) in para.shaped.clusters.iter().enumerate() {
            if is_gap(&para.shaped, c) {
                gap = any;
            } else if !c.glyphs.is_empty() {
                if gap && n >= para.shaped.label {
                    apart.push(c.at);
                    gap = false;
                }
                any = true;
            }
        }
        Says { para: Some(para.para.id), chars: para.para.text.chars().collect(), apart }
    }

    /// What each letter of a line stands for, with a space in front of those that stand apart. Several
    /// that say something together say it once, and it is empty for the others.
    pub fn letters(&self, s: &Shaped, letters: &[Letter]) -> Vec<(bool, String)> {
        let mut out = Vec::with_capacity(letters.len());
        for all in letters.chunk_by(|a, b| a.cluster.at == b.cluster.at && a.label == b.label) {
            let (label, c) = (all[0].label, all[0].cluster);
            let said = if label { s.said.clone() } else { self.cluster(s, c) };
            let from = out.len();
            // The space after a number in a list is not part of what it says.
            let n = said.chars().count();
            if n == all.len() || (label && n + 1 == all.len()) {
                out.extend(said.chars().chain([' ']).take(all.len()).map(|c| (false, String::from(c))));
            } else {
                out.push((false, said));
                out.extend(all[1..].iter().map(|_| (false, String::new())));
            }
            out[from].0 = !label && self.apart.binary_search(&c.at).is_ok();
        }
        out
    }

    /// What a part of the paragraph says to the eye, without the number in front of it and the marks of notes.
    pub fn shown(&self, s: &Shaped, range: Range<u32>) -> String {
        let all = &s.clusters[s.label..];
        let all = &all[all.partition_point(|c| c.at < range.start)..];
        let all = &all[..all.partition_point(|c| c.at < range.end)];
        let mut out = String::new();
        for c in all.chunk_by(|a, b| a.at == b.at).map(|same| &same[0]) {
            if is_gap(s, c) {
                out.push(' ');
            } else if c.kind != Kind::SoftHyphen && s.notes.binary_search_by_key(&c.at, |n| n.0).is_err() {
                out += &self.cluster(s, c);
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn cluster(&self, s: &Shaped, c: &Cluster) -> String {
        let f = &s.looks[usize::from(c.look)].format;
        if let Ok(i) = s.stands.binary_search_by_key(&c.at, |t| t.0) {
            return s.stands[i].1.chars().map(|c| sign(&f.ascii, c)).collect();
        }
        if c.kind == Kind::SoftHyphen {
            return '\u{AD}'.into();
        }
        let from = (c.at as usize).min(self.chars.len());
        let to = (from + usize::from(c.len.max(1))).min(self.chars.len());
        let text = self.chars[from..to].iter().filter(|c| **c != OBJECT && !c.is_control());
        if f.caps || f.small_caps {
            return text.flat_map(|c| c.to_uppercase()).collect();
        }
        text.map(|c| sign(&f.ascii, *c)).collect()
    }
}

/// What a character means in a font, where some have signs in place of letters.
fn sign(font: &str, c: char) -> char {
    let private = |c: char| ('\u{E000}'..='\u{F8FF}').contains(&c);
    match symbol(font, c).unwrap_or(c) {
        c if private(c) => '•',
        c => c,
    }
}
