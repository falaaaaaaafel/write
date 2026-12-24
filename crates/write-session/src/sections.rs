//! Sections: where they end, which part of the text a change to its pages is for, and headers that follow
//! those of the section before.
use crate::{Error, Motion, Session};
use std::ops::Range;
use write_doc::{Editor, Keep, PageChange, Pos, Selection, Start, model::*, table::Reach};

/// Which part of the document a change to its pages is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The sections that the selection touches.
    Sections,
    /// The selected paragraphs, or the table with the caret. They get a section of their own.
    Selection,
    /// The paragraph with the caret and all after it.
    Onward,
    Document,
}

/// What becomes of the pages when a selection goes that reaches from one section into another. A break
/// between sections that look different only goes when nothing else does: text that is deleted never changes
/// how the text that stays looks.
pub(crate) enum Crossing {
    /// The text goes as it does anywhere else.
    None,
    /// Text stays on both sides, so the break does too.
    Apart(Pos, Pos),
    /// Text stays in the first section only, which keeps its pages. These are the ends in between.
    First(Vec<NodeId>),
}

impl Crossing {
    /// Deletes the selection that it was asked for and returns where that was.
    pub(crate) fn delete(&self, e: &mut Editor, selection: Selection) -> write_doc::Result<Pos> {
        match self {
            Crossing::Apart(from, to) => return e.delete_apart(*from, *to),
            Crossing::First(ends) => ends.iter().try_for_each(|end| e.unite_sections(*end, Keep::First))?,
            Crossing::None => {}
        }
        e.delete_chosen(selection)
    }
}

/// Marks between paragraphs, such as the start of a bookmark, are no part of the text.
fn is_text(b: &Block) -> bool {
    matches!(b, Block::Para(_) | Block::Group(_))
}

/// The formatting of a paragraph that has a style and nothing else. Without a name that is the usual one.
pub(crate) fn styled(style: &str) -> Props {
    let name = format!("<w:pStyle w:val=\"{style}\"/>");
    Props::default().with("pStyle", (!style.is_empty()).then_some(&name))
}

/// Gives the first paragraph of a section other looks, when it is a new one.
pub(crate) fn put_on(e: &mut Editor, at: Pos, looks: Option<Props>) -> write_doc::Result<Pos> {
    if let Some(looks) = looks.filter(|_| e.snapshot().para(at.para).is_none()) {
        let end = e.para(at.para)?.props.get("sectPr").map(str::to_string);
        e.set_props(at.para, &looks.with("sectPr", end.as_deref()))?;
    }
    Ok(at)
}

impl Session {
    pub(crate) fn crossing(&self, selection: Selection) -> Crossing {
        let (snap, sections) = (self.snapshot(), &self.layout().sections);
        if sections.len() == 1 || selection.anchor.para == selection.head.para {
            return Crossing::None;
        }
        let Some(Reach::Text(from, to)) = snap.reach(selection) else { return Crossing::None };
        let blocks = &snap.body().blocks;
        let holds = |b: &Block, id| b.find_para(&mut |p| (p.id == id).then_some(())).is_some();
        let place = |n: usize| Some((n, sections.iter().position(|s| s.blocks.contains(&n))?));
        let first = blocks.iter().position(|b| b.id() == from.para).and_then(place);
        let last = blocks.iter().position(|b| holds(b, to.para)).and_then(place);
        let (Some((i, a)), Some((j, z))) = (first, last) else { return Crossing::None };
        if a >= z || sections[a].same_pages(&sections[z]) {
            return Crossing::None;
        }
        let some = |blocks: &[Block]| blocks.iter().any(is_text);
        let before = !self.edges(from).0 || some(&blocks[sections[a].blocks.start..i]);
        let after = !self.edges(to).1 || some(&blocks[j + 1..sections[z].blocks.end.max(j + 1)]);
        match (before, after) {
            (true, true) => Crossing::Apart(from, to),
            (true, false) => Crossing::First(sections[a..z].iter().map(|s| s.id).collect()),
            _ => Crossing::None,
        }
    }

    /// The section whose end is all that is selected.
    fn selected_break(&self) -> Option<usize> {
        let Some(Reach::Text(from, to)) = self.snapshot().reach(self.selection) else { return None };
        let sections = &self.layout().sections;
        let n = sections[..sections.len() - 1].iter().position(|s| s.id == from.para)?;
        let next = self.neighbour(from.para, true)?.id;
        (self.edges(from).1 && next == to.para && self.edges(to).0).then_some(n)
    }

    /// The parts of the document that can have other pages than the rest, as things are now.
    pub fn scopes(&self) -> Vec<Scope> {
        let here = self.touched();
        let part = here.is_some() && (self.any_selected() || self.splits_table());
        let mut out = vec![Scope::Sections];
        out.extend(part.then_some(Scope::Selection));
        out.extend(here.is_some().then_some(Scope::Onward));
        out.extend((self.layout().sections.len() > self.sections_here().len()).then_some(Scope::Document));
        out
    }

    /// The blocks of the body that the selection touches. One that it only reaches the start of is none.
    fn touched(&self) -> Option<Range<usize>> {
        let (from, to) = self.snapshot().ordered(self.selection)?;
        let blocks = &self.snapshot().body().blocks;
        let find = |id: NodeId| blocks.iter().position(|b| b.find_para(&mut |p| (p.id == id).then_some(())).is_some());
        let (a, z) = (find(from.para)?, find(to.para)?);
        Some(a..if to.at == 0 && z > a { z } else { z + 1 })
    }

    /// Changes the pages of a part of the document. A part that is less than a section becomes one.
    pub fn change_pages(&mut self, scope: Scope, changes: &[PageChange]) -> Result<(), Error> {
        let all = self.layout().sections.len();
        match (scope, self.touched()) {
            (Scope::Selection, Some(blocks)) => self.part_pages(blocks, false, changes),
            (Scope::Onward, Some(blocks)) => self.part_pages(blocks.start..usize::MAX, true, changes),
            (Scope::Document, _) => self.section_pages(0..all, changes),
            _ => self.section_pages(self.sections_here(), changes),
        }
    }

    fn section_pages(&mut self, range: Range<usize>, changes: &[PageChange]) -> Result<(), Error> {
        let ids: Vec<NodeId> = self.layout().sections[range].iter().map(|s| s.id).collect();
        let margin = self.margin();
        self.dress(|e| ids.iter().try_for_each(|id| e.change_page(*id, changes)))?;
        // The page may show another header from now on.
        match margin {
            Some(m) if self.margin().map(|n| n.page) != Some(m.page) => {
                self.enter_margin(m.page.min(self.layout().pages.len() - 1), m.footer)
            }
            _ => Ok(()),
        }
    }

    /// Gives some blocks of the body sections of their own, and changes the pages of those. With
    /// `onward`, that is all from the caret on.
    fn part_pages(&mut self, blocks: Range<usize>, onward: bool, changes: &[PageChange]) -> Result<(), Error> {
        // What holds for all pages needs no section of its own.
        if changes.iter().all(PageChange::is_for_all) {
            return self.section_pages(0..self.layout().sections.len(), changes);
        }
        // Other columns can stand on the same page.
        let columns = changes.iter().all(|c| matches!(c, PageChange::Columns(_)));
        let start = if columns { Start::Continuous } else { Start::NextPage };
        let snap = self.snapshot().clone();
        let body = &snap.body().blocks;
        let text = |n: &usize| is_text(&body[*n]);
        let sections = self.layout().sections.clone();
        let of = |block: usize| sections.iter().position(|s| s.blocks.contains(&block)).unwrap_or(0);
        let mut a = blocks.start;
        let Some(z) = (a..blocks.end.min(body.len())).rev().find(text) else { return Ok(()) };
        let caret = self.selection.head;
        // At the end of a paragraph it is what comes next.
        let past = onward && caret.at > 0 && self.edges(caret).1 && body[a].id() == caret.para;
        let next = (a + 1..body.len()).find(text).filter(|_| past);
        a = next.unwrap_or(a);
        let before = (sections[of(a)].blocks.start..a).rev().find(text).map(|n| body[n].id());
        // An empty paragraph right below may end the section already.
        let below = (z + 1..body.len()).find(text).map(|n| &body[n]);
        let ends = matches!(below, Some(Block::Para(p)) if p.is_empty() && p.props.has("sectPr"));
        let looks = self.looks_after(caret);
        self.dress_near(|e, selection| {
            if past && next.is_none() {
                let new = e.break_section(caret, start)?;
                put_on(e, new, looks)?;
                *selection = Selection::caret(new);
                let end = e.section_end(new.para)?;
                return e.change_page(end, changes);
            }
            if let Some(p) = next.and_then(|n| body[n].find_para(&mut |p| Some(p.id))) {
                *selection = Selection::caret(Pos { para: p, at: 0 });
            }
            if !onward && !ends {
                e.end_after(body[z].id(), start)?;
            }
            if let Some(b) = before {
                e.end_after(b, start)?;
            }
            let mut ends = vec![e.section_end(body[a].id())?];
            if of(z) > of(a) {
                ends.extend(sections[of(a) + 1..of(z)].iter().map(|s| s.id));
                ends.push(e.section_end(body[z].id())?);
            }
            ends.iter().try_for_each(|id| e.change_page(*id, changes))
        })
    }

    /// Whether a paragraph stands in the text itself, and not in a table or a content control.
    fn splits(&self, id: NodeId) -> bool {
        self.snapshot().body().blocks.iter().any(|b| b.id() == id)
    }

    // --- Breaks ---------------------------------------------------------------------------------

    /// Whether a section can begin here. In a table that is with the row that has the caret.
    pub fn can_begin_section(&self) -> bool {
        self.splits(self.selection.head.para) || self.splits_table()
    }

    /// Begins a new section where the caret is.
    pub fn section_break(&mut self, start: Start) -> Result<(), Error> {
        if self.splits_table() {
            return self.break_table(|e, between| e.end_with(between.para, start).map(|()| None));
        }
        if !self.can_begin_section() {
            return Ok(());
        }
        self.let_go();
        let looks = self.looks_after(self.selection.head);
        self.change(|e, at| {
            let new = e.break_section(at, start)?;
            put_on(e, new, looks)
        })
    }

    /// How a new paragraph looks after a heading or an item of a list that a section ends with. It is
    /// neither of those.
    fn looks_after(&self, at: Pos) -> Option<Props> {
        let look = &self.layout().shown(at.para)?.format;
        let plain = self.edges(at).1 && (look.outline.is_some() || look.list.is_some());
        plain.then(|| styled(&self.next_style(at.para).unwrap_or_default()))
    }

    /// Puts the caret where a section begins.
    pub fn go_to_section(&mut self, n: usize) -> Result<(), Error> {
        self.leave_margin()?;
        let Some(blocks) = self.layout().sections.get(n).map(|s| s.blocks.clone()) else { return Ok(()) };
        let first = self.snapshot().body().blocks[blocks].iter().find_map(|b| b.find_para(&mut |p| Some(p.id)));
        if let Some(para) = first {
            let at = Pos { para, at: 0 };
            self.select(at, at);
        }
        Ok(())
    }

    /// The section whose end is what would go: all that is selected, or else right beside the caret on the
    /// side that `motion` leads to.
    pub fn break_beside(&self, motion: Motion) -> Option<usize> {
        if self.any_selected() {
            return self.selected_break();
        }
        let here = self.selection.head;
        let (first, last) = self.edges(here);
        let back = matches!(motion, Motion::Left | Motion::WordLeft | Motion::LineStart);
        // The number of an item goes before that.
        if !(if back { first } else { last }) || back && self.in_list(here.para) {
            return None;
        }
        let end = if back { self.neighbour(here.para, false)?.id } else { here.para };
        if !self.beside(here.para, end) {
            return None;
        }
        let sections = &self.layout().sections;
        sections[..sections.len() - 1].iter().position(|s| s.id == end)
    }

    /// Whether the pages of a section look other than those of the next one.
    pub fn sections_differ(&self, first: usize) -> bool {
        let s = &self.layout().sections;
        s.get(first).zip(s.get(first + 1)).is_some_and(|(a, b)| !a.same_pages(b))
    }

    /// Takes away the end of a section, which becomes one with the next.
    pub fn join_sections(&mut self, first: usize, keep: Keep) -> Result<(), Error> {
        let sections = &self.layout().sections;
        let Some(end) = sections.get(first).filter(|_| first + 1 < sections.len()).map(|s| s.id) else {
            return Ok(());
        };
        let next = self.neighbour(end, true).map(|p| Pos { para: p.id, at: 0 });
        let alone = self.selected_break() == Some(first);
        self.dress_near(|e, selection| {
            if alone && let Some((from, _)) = e.snapshot().ordered(*selection) {
                *selection = Selection::caret(from);
            }
            if let (true, Some(next)) = (e.join_sections(end, keep)?, next) {
                for at in [&mut selection.anchor, &mut selection.head] {
                    if at.para == end {
                        *at = next;
                    }
                }
            }
            Ok(())
        })
    }

    // --- Headers that follow others ---------------------------------------------------------------

    /// Whether the header or footer with the caret could be that of the section before.
    pub fn can_link(&self) -> bool {
        self.margin().is_some_and(|m| m.section > 0)
    }

    /// Whether that would take text away that the section before does not have in its header or footer.
    pub fn margin_would_go(&self) -> bool {
        let Some(m) = self.margin().filter(|m| m.section > 0 && !m.shared()) else { return false };
        let text = |section: usize| -> Vec<String> {
            let s = &self.layout().sections[section];
            let part = if m.footer { &s.footers } else { &s.headers }.get(&m.which);
            let story = part.and_then(|p| self.snapshot().story(p));
            story.map_or(vec![], |t| t.paras().iter().map(|p| p.plain()).filter(|t| !t.is_empty()).collect())
        };
        let own = text(m.section);
        !own.is_empty() && own != text(m.section - 1)
    }

    /// Makes the header or footer with the caret that of the section before, or gives the section one of
    /// its own, which begins as a copy.
    pub fn link_margin(&mut self, on: bool) -> Result<(), Error> {
        let Some(m) = self.margin().filter(|m| m.section > 0 && m.shared() != on) else { return Ok(()) };
        let from = self.away.and_then(|a| a.from);
        self.forget_empty()?;
        // Where the caret is in the header, whose text goes on being the same.
        let head = self.selection.head;
        let paras = |s: &Session, id: NodeId| -> Vec<NodeId> {
            let story = s.snapshot().stories.iter().find(|t| t.para(id).is_some());
            story.into_iter().flat_map(|t| t.paras()).map(|p| p.id).collect()
        };
        let was = paras(self, head.para).iter().position(|p| *p == head.para);
        if was.is_none() {
            // It was empty and has gone.
            match from {
                Some(f) => self.return_to(f),
                None => self.go_home(),
            }
        }
        let owner = self.layout().sections[m.section].id;
        let like = self.layout().margin(m.page, m.footer).map(str::to_string);
        self.dress(|e| match on {
            true => e.link_margin(owner, m.footer, m.which),
            false => e.own_margin(owner, m.footer, m.which, like.as_deref()).map(drop),
        })?;
        self.enter_margin(m.page.min(self.layout().pages.len() - 1), m.footer)?;
        if let Some(p) = was.and_then(|n| paras(self, self.selection.head.para).get(n).copied()) {
            let at = self.snap(Pos { para: p, at: head.at });
            self.stand(at, at, false);
        }
        Ok(())
    }

    /// The pages that show the header or footer with the caret. What is written there changes them all.
    pub fn margin_pages(&self) -> Vec<usize> {
        let Some(m) = self.margin() else { return vec![] };
        let l = self.layout();
        let Some(part) = l.margin(m.page, m.footer) else { return vec![m.page] };
        (0..l.pages.len()).filter(|n| l.margin(*n, m.footer) == Some(part)).collect()
    }
}
