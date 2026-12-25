//! What a document says about proofreading.
use crate::{
    Editor, Result, Snapshot,
    field::{Field, Mark, pass},
    format::{CellText, Formats, on},
    model::{IdMap, Para, Props},
    xml::El,
};
use std::{ops::Range, sync::Arc};

/// How some letters are to be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proofing {
    /// As files name it, such as `en-US`.
    pub language: Option<Arc<str>>,
    /// Nobody is to look for mistakes in them.
    pub skip: bool,
    pub italic: bool,
    pub hidden: bool,
}

/// What [`Proofing`] is made of.
const PARTS: [&str; 4] = ["lang", "noProof", "i", "vanish"];

/// The setting that keeps the marks of mistakes out of sight.
const HIDES: &str = "hideSpellingErrors";

impl Formats {
    /// How letters are to be read in a paragraph with this style.
    pub fn proofing(&self, style: &str, cell: Option<&CellText>, run: &Props) -> Proofing {
        let all = self.letters(style, cell, run);
        let is = |key: &str| on(all.get(key)).unwrap_or(false);
        Proofing {
            language: all.get("lang").and_then(El::val).filter(|l| !l.is_empty()).map(Arc::from),
            skip: is("noProof"),
            italic: is("i"),
            hidden: is("vanish"),
        }
    }

    /// Whether all letters are read as they were with the definitions from before, whatever else changed.
    pub fn proofs_like(&self, old: &Formats) -> bool {
        self.letters_like(old, &PARTS)
    }
}

impl Snapshot {
    /// Whether mistakes are not to be marked in this document.
    pub fn hides_mistakes(&self) -> bool {
        on(self.settings.get(HIDES).as_ref()).unwrap_or(false)
    }
}

impl Editor<'_> {
    pub fn hide_mistakes(&mut self, hide: bool) -> Result<()> {
        self.set_switch(HIDES, hide)
    }
}

/// Finds the parts of paragraphs that show what a field works out: a list, a reference, a citation. What a link says
/// is text like any other, and so is what was filled in on a form. It remembers each paragraph, as reading the marks of all fields takes a while.
#[derive(Default)]
pub struct Filled {
    known: IdMap<Own>,
}

/// What a paragraph says by itself.
struct Own {
    para: Arc<Para>,
    /// No field goes on into it, or out of it.
    whole: bool,
    parts: Vec<Range<usize>>,
}

fn is_filled<P>(f: &Field<P>) -> bool {
    !matches!(&*f.name(), "HYPERLINK" | "FORMTEXT")
}

impl Own {
    fn of(para: &Arc<Para>) -> Own {
        let (mut open, mut whole, mut parts) = (Vec::new(), true, Vec::new());
        for (at, r) in para.spans() {
            let Some(o) = &r.obj else { continue };
            let begins = |m: Mark| matches!(m, Mark::Begin { .. } | Mark::Simple { .. });
            whole &= !open.is_empty() || o.mark().is_none_or(begins);
            parts.extend(pass(&mut open, o, at, at + r.len).filter(is_filled).map(|f| f.range));
        }
        Own { para: para.clone(), whole: whole && open.is_empty(), parts }
    }
}

impl Filled {
    /// The parts of each of these paragraphs, which are all of a story.
    pub fn of(&mut self, paras: &[&Arc<Para>]) -> Vec<Vec<Range<usize>>> {
        let mut before = std::mem::take(&mut self.known);
        let mut out = Vec::with_capacity(paras.len());
        let (mut open, mut over) = (Vec::new(), Vec::new());
        for (n, p) in paras.iter().enumerate() {
            let own = before.remove(&p.id).filter(|o| Arc::ptr_eq(&o.para, p)).unwrap_or_else(|| Own::of(p));
            if !own.whole {
                p.pass_fields(&mut open, |at| (n, at), &mut over);
            }
            out.push(own.parts.clone());
            self.known.insert(p.id, own);
        }
        for f in over.iter().filter(|f| f.range.start.0 < f.range.end.0 && is_filled(f)) {
            let ((first, from), (last, to)) = (f.range.start, f.range.end);
            for n in first..=last {
                let from = if n == first { from } else { 0 };
                out[n].push(from..if n == last { to } else { paras[n].len() });
            }
        }
        out
    }
}
