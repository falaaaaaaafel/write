//! How the selected text looks, for buttons and boxes to show.
use crate::Session;
use std::{collections::HashSet, ops::Range, sync::Arc};
use write_doc::{Capitals, CharChange, Snapshot, format::*, lists::ListKind, model::*, typing_props};

/// Formatting that is on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Bold,
    Italic,
    Underline,
    Strike,
    DoubleStrike,
    Sub,
    Super,
    SmallCaps,
    AllCaps,
    Hidden,
}

impl Toggle {
    pub fn of(self, f: &CharFormat) -> bool {
        match self {
            Toggle::Bold => f.bold,
            Toggle::Italic => f.italic,
            Toggle::Underline => f.underline.is_some(),
            Toggle::Strike => f.strike,
            Toggle::DoubleStrike => f.double_strike,
            Toggle::Sub => f.baseline == Baseline::Sub,
            Toggle::Super => f.baseline == Baseline::Super,
            // Capitals of any kind win over small ones.
            Toggle::SmallCaps => f.small_caps && !f.caps,
            Toggle::AllCaps => f.caps,
            Toggle::Hidden => f.hidden,
        }
    }
    pub fn change(self, on: bool) -> CharChange {
        let base = |b| CharChange::Baseline(if on { b } else { Baseline::Normal });
        let case = |c| CharChange::Case(if on { c } else { Capitals::AsTyped });
        match self {
            Toggle::Bold => CharChange::Bold(on),
            Toggle::Italic => CharChange::Italic(on),
            Toggle::Underline => CharChange::Underline(on.then_some("single")),
            Toggle::Strike => CharChange::Strike(on),
            Toggle::DoubleStrike => CharChange::DoubleStrike(on),
            Toggle::Sub => base(Baseline::Sub),
            Toggle::Super => base(Baseline::Super),
            Toggle::SmallCaps => case(Capitals::Small),
            Toggle::AllCaps => case(Capitals::All),
            Toggle::Hidden => CharChange::Hidden(on),
        }
    }
}

/// Every look there is in the selection, each of them once.
#[derive(Debug, Default)]
pub struct Look {
    letters: Vec<CharFormat>,
    paras: Vec<(ParaFormat, Option<ListKind>)>,
}

fn agree<T: PartialEq>(mut all: impl Iterator<Item = T>) -> Option<T> {
    let first = all.next()?;
    all.all(|x| x == first).then_some(first)
}

impl Look {
    /// The look of a style.
    pub fn of(para: ParaFormat, letters: CharFormat) -> Look {
        Look { letters: vec![letters], paras: vec![(para, None)] }
    }
    /// Something about the letters, or `None` when they differ in it.
    pub fn letter<T: PartialEq>(&self, f: impl Fn(&CharFormat) -> T) -> Option<T> {
        agree(self.letters.iter().map(f))
    }
    /// Something about the paragraphs, or `None` when they differ in it.
    pub fn para<T: PartialEq>(&self, f: impl Fn(&ParaFormat) -> T) -> Option<T> {
        agree(self.paras.iter().map(|p| f(&p.0)))
    }
    /// Whether all of it has this.
    pub fn has(&self, t: Toggle) -> bool {
        self.letter(|f| t.of(f)) == Some(true)
    }
    /// The list that all of it is in, by what stands in front of the paragraphs.
    pub fn list(&self) -> Option<ListKind> {
        agree(self.paras.iter().map(|p| p.1.clone())).flatten()
    }
}

/// A look with what it was made from.
pub(crate) type Seen = (write_doc::Selection, Arc<Snapshot>, Option<Props>, Arc<Look>);

/// A paragraph that is selected, or the part of it that is.
pub(crate) struct Part {
    pub para: Arc<Para>,
    pub range: Range<usize>,
    /// Whether the end of the paragraph is selected too.
    pub mark: bool,
    pub style: Arc<str>,
    pub cell: Option<Arc<CellText>>,
}

impl Part {
    /// What properties mean here depends on this and on the properties.
    pub fn place(&self) -> (Arc<str>, usize) {
        (self.style.clone(), self.cell.as_ref().map_or(0, |c| Arc::as_ptr(c) as usize))
    }
    /// The runs with letters or something that stands between them like one.
    pub fn runs(&self) -> impl Iterator<Item = &Run> {
        let inside = |(at, r): &(usize, &Run)| *at < self.range.end && at + r.len > self.range.start;
        self.para.spans().filter(inside).map(|(_, r)| r).filter(|r| shows(r))
    }
}

/// Whether a run is something that a reader sees, and not a bookmark, the code of a field, or the like.
pub(crate) fn shows(r: &Run) -> bool {
    let code = |o: &Obj| matches!(o.name(), "w:fldChar" | "w:instrText" | "w:lastRenderedPageBreak");
    r.obj.as_ref().is_none_or(|o| o.is_letter() && !code(o))
}

impl Session {
    pub(crate) fn part(&self, para: &Arc<Para>, range: Range<usize>) -> Part {
        Part {
            style: self.layout().formats.style_of(&para.props),
            cell: self.layout().shown(para.id).and_then(|b| b.cell.clone()),
            mark: range.end > para.len(),
            range: range.start..range.end.min(para.len()),
            para: para.clone(),
        }
    }

    /// The paragraphs that are selected, in order. With only a caret that is the one it is in.
    pub(crate) fn parts(&self) -> Vec<Part> {
        let head = self.selection.head;
        if !self.any_selected() {
            let p = self.snapshot().para(head.para);
            return p.map(|p| self.part(p, head.at..head.at)).into_iter().collect();
        }
        let chosen = self.snapshot().chosen(self.selection);
        chosen.paras.into_iter().map(|(p, r)| self.part(&p, r)).collect()
    }

    /// Whether more than one paragraph is selected. In a long text that is known long before all its parts are.
    pub(crate) fn several(&self) -> bool {
        self.selection.anchor.para != self.selection.head.para || self.parts().len() > 1
    }

    /// The properties that text typed at the caret gets.
    pub(crate) fn typing(&self) -> Props {
        let head = self.selection.head;
        let there = || self.snapshot().para(head.para).map(|p| typing_props(p, head.at));
        self.pending.clone().or_else(there).unwrap_or_default()
    }

    /// How the selected text looks, or else the text that would be typed at the caret.
    pub fn look(&self) -> Arc<Look> {
        if let Some((selection, snapshot, pending, look)) = &*self.seen.borrow()
            && *selection == self.selection
            && Arc::ptr_eq(snapshot, self.snapshot())
            && *pending == self.pending
        {
            return look.clone();
        }
        let look = Arc::new(self.look_now());
        *self.seen.borrow_mut() = Some((self.selection, self.snapshot().clone(), self.pending.clone(), look.clone()));
        look
    }

    fn look_now(&self) -> Look {
        let f = &self.layout().formats;
        let mut out = Look::default();
        // Most of a long text looks the same, so each look is worked out only once.
        let (mut letters, mut paras) = (HashSet::new(), HashSet::new());
        for p in self.parts() {
            let cell = p.cell.as_deref();
            if paras.insert((p.place(), p.para.props.with("rPr", None))) {
                let format = f.para(&p.para.props, cell);
                let kind = format.list.and_then(|(num, level)| f.numbering.kind(num, level));
                if !out.paras.iter().any(|o| o.0 == format) {
                    out.paras.push((format, kind));
                }
            }
            let mut add = |props: &Props| {
                if letters.insert((p.place(), props.clone())) {
                    let format = f.run(&p.style, cell, props);
                    if !out.letters.contains(&format) {
                        out.letters.push(format);
                    }
                }
            };
            if !self.any_selected() {
                add(&self.typing());
            } else {
                p.runs().for_each(|r| add(&r.props));
                if p.para.is_empty() {
                    add(&p.para.mark());
                }
            }
        }
        // Only the end of a paragraph is selected, or what does not show.
        if out.letters.is_empty()
            && let Some(p) = self.parts().first()
        {
            out.letters.push(f.run(&p.style, p.cell.as_deref(), &p.para.mark()));
        }
        out
    }
}
