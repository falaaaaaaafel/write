//! Pages: paper and margins, breaks, headers and footers, and page numbers.
use crate::{Error, Session};
use std::{ops::Range, sync::Arc};
use write_doc::{Editor, PageChange, ParaChange, Pos, Selection, Which, format::Align, model::*};
use write_layout::{Area, section::Section};

/// The header or footer that is being written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Margin {
    pub page: usize,
    pub footer: bool,
    pub which: Which,
    pub section: usize,
    /// It belongs to an earlier section, and this one shows the same.
    pub shared: bool,
}

/// What to remember while the caret is in a header or footer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Away {
    /// Where the caret was in the text, unless undo led straight into the header.
    from: Option<Selection>,
    /// The header that was made to write in it, with the number of steps there were then. When
    /// nothing comes of it, it goes away again.
    made: Option<(NodeId, usize)>,
}

/// The fields that count pages.
const COUNTING: [&str; 3] = ["PAGE", "NUMPAGES", "SECTIONPAGES"];

/// The fields of a paragraph that count pages: where they are and which one it is.
fn counting(p: &Para) -> Vec<(Range<usize>, &'static str)> {
    let mut out = Vec::new();
    let mut open: Vec<(usize, String)> = Vec::new();
    for (at, r) in p.spans() {
        let Some(o) = &r.obj else { continue };
        match o.name() {
            "w:fldChar" if o.xml.contains("\"begin\"") => open.push((at, String::new())),
            "w:fldChar" if o.xml.contains("\"end\"") => {
                let Some((from, code)) = open.pop() else { continue };
                let word = code.split_whitespace().next().unwrap_or("").to_uppercase();
                if let Some(name) = COUNTING.iter().find(|n| **n == word) {
                    out.push((from..at + r.len, *name));
                }
            }
            "w:instrText" => {
                if let (Some(f), Some(e)) = (open.last_mut(), o.el()) {
                    f.1.push_str(&e.text());
                }
            }
            "w:fldSimple" if o.kind == ObjKind::Open => {
                let code = o.el().and_then(|e| e.attr("w:instr").map(str::to_string)).unwrap_or_default();
                open.push((at, code));
            }
            "w:fldSimple" if o.kind == ObjKind::Close => {
                let Some((from, code)) = open.pop() else { continue };
                let word = code.split_whitespace().next().unwrap_or("").to_uppercase();
                if let Some(name) = COUNTING.iter().find(|n| **n == word) {
                    out.push((from..at + r.len, *name));
                }
            }
            _ => {}
        }
    }
    out
}

fn numbered(p: &Para) -> bool {
    counting(p).iter().any(|f| f.1 == "PAGE")
}

/// Words that go with a page number, as in “Page 3 of 9”.
const AROUND: [&str; 8] = ["page", "p", "pg", "of", "halaman", "hal", "hlm", "dari"];

/// Whether a paragraph is there for the page number only, and not for other text that shares its line,
/// such as the name of the author.
fn only_number(p: &Para) -> bool {
    let fields = counting(p);
    let mut at = 0;
    let mut rest = String::new();
    for (r, _) in &fields {
        rest.push_str(&p.plain_in(at..r.start));
        at = r.end;
    }
    rest.push_str(&p.plain_in(at..p.len()));
    let mut words = rest.split(|c: char| !c.is_alphanumeric() && c != OBJECT).filter(|w| !w.is_empty());
    numbered(p) && !rest.contains('\t') && words.all(|w| AROUND.contains(&w.to_lowercase().as_str()))
}

impl Session {
    /// The sections that the selection touches.
    pub fn sections_here(&self) -> Range<usize> {
        let l = self.layout();
        let on_page = |page: usize| l.pages.get(page).map_or(0, |p| p.section);
        let blocks = &self.snapshot().body().blocks;
        let find = |id: NodeId| {
            let i = blocks.iter().position(|b| b.find_para(&mut |p| (p.id == id).then_some(())).is_some())?;
            l.sections.iter().position(|s| s.blocks.contains(&i))
        };
        let head = self.selection.head.para;
        // Headers and notes are on the pages of a section and not in it.
        let Some(a) = find(head) else { return on_page(self.near)..on_page(self.near) + 1 };
        let b = if self.selection.anchor.para == head { a } else { find(self.selection.anchor.para).unwrap_or(a) };
        a.min(b)..a.max(b) + 1
    }

    /// The setup of the first section that the selection touches.
    pub fn section(&self) -> &Section {
        &self.layout().sections[self.sections_here().start]
    }

    /// Changes the pages of the selected sections, or of all of them.
    pub fn change_pages(&mut self, whole: bool, changes: &[PageChange]) -> Result<(), Error> {
        let range = if whole { 0..self.layout().sections.len() } else { self.sections_here() };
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

    /// The page that the caret is on.
    pub fn near_page(&self) -> usize {
        self.near
    }

    /// Puts the caret at the top of a page, in the text.
    pub fn go_to_page(&mut self, page: usize) -> Result<(), Error> {
        self.leave_margin()?;
        if let Some((para, at, _)) = self.layout().hit(page, 0.0, 0.0, &[Area::Body]) {
            self.near = page;
            self.select(Pos { para, at }, Pos { para, at });
        }
        Ok(())
    }

    // --- Breaks ---------------------------------------------------------------------------------

    /// Whether the text can go on on a new page here: in a table, a note or a header it cannot.
    pub fn can_break(&self) -> bool {
        let head = self.selection.head.para;
        self.snapshot().body().para(head).is_some() && self.cell_of(head).is_none()
    }

    /// Whether a page can begin here.
    pub fn can_begin_page(&self) -> bool {
        self.can_break() || self.splits_table()
    }

    /// Goes on on a new page. In a table that is the row with the caret.
    pub fn page_break(&mut self) -> Result<(), Error> {
        if self.splits_table() { self.break_table() } else { self.break_pages(1) }
    }

    /// Puts an empty page where the caret is.
    pub fn blank_page(&mut self) -> Result<(), Error> {
        self.break_pages(2)
    }

    fn break_pages(&mut self, times: usize) -> Result<(), Error> {
        if !self.can_break() {
            return Ok(());
        }
        self.let_go();
        let formats = self.layout().formats.clone();
        self.change(|e, mut at| {
            for _ in 0..times {
                let p = e.para(at.para)?;
                let alone = p.plain_in(0..at.at).is_empty();
                let next = e.break_page(at)?;
                // A break of its own is no heading and no item of a list.
                let look = formats.para(&p.props, None);
                if alone && (look.outline.is_some() || look.list.is_some()) {
                    e.set_props(at.para, &Props::default())?;
                }
                at = next;
            }
            Ok(at)
        })
    }

    // --- Headers and footers --------------------------------------------------------------------

    /// The header or footer that the caret is in.
    pub fn margin(&self) -> Option<Margin> {
        let footer = match self.layout().area_of(self.selection.head.para)? {
            Area::Header => false,
            Area::Footer => true,
            _ => return None,
        };
        self.margin_of(self.near, footer)
    }

    /// The header or footer of a page, whether there is something in it or not.
    pub fn margin_of(&self, page: usize, footer: bool) -> Option<Margin> {
        let p = self.layout().pages.get(page)?;
        let own = self.layout().sections[p.section].own.contains(&(footer, p.which));
        Some(Margin { page, footer, which: p.which, section: p.section, shared: p.section > 0 && !own })
    }

    /// The nearest page after the caret, or before it, with a header that is another one by its kind or
    /// its section, and whether the caret is in a footer.
    pub fn margin_beside(&self, next: bool) -> Option<(usize, bool)> {
        let m = self.margin()?;
        let l = self.layout();
        let other = |p: &usize| (l.pages[*p].section, l.pages[*p].which) != (m.section, m.which);
        let page = if next { (m.page + 1..l.pages.len()).find(other) } else { (0..m.page).rev().find(other) };
        Some((page?, m.footer))
    }

    /// The first paragraph of a header or footer, when a page has it.
    fn first_in(&self, page: usize, footer: bool) -> Option<NodeId> {
        let story = self.snapshot().story(self.layout().margin(page, footer)?)?;
        story.paras().into_iter().find(|p| self.layout().shown(p.id).is_some()).map(|p| p.id)
    }

    /// The section that a header belongs to when this one shows it: an earlier one, unless it has
    /// its own.
    fn owner(&self, section: usize, footer: bool, which: Which) -> NodeId {
        let all = &self.layout().sections;
        let own = (0..=section).rev().find(|i| all[*i].own.contains(&(footer, which)));
        all[own.unwrap_or(0)].id
    }

    /// Goes to write in the header or footer of a page, which gets one when it has none.
    pub fn enter_margin(&mut self, page: usize, footer: bool) -> Result<(), Error> {
        let from = if self.in_margin() { self.away.and_then(|a| a.from) } else { Some(self.selection) };
        self.forget_empty()?;
        let Some(p) = self.layout().pages.get(page) else { return Ok(()) };
        let mut made = None;
        let id = match self.first_in(page, footer) {
            Some(id) => id,
            None => {
                let (owner, which) = (self.owner(p.section, footer, p.which), p.which);
                self.settle_typing();
                let mut new = NodeId::NONE;
                let step = self.doc.edit(Some(from.unwrap_or(self.selection)), |e| {
                    new = e.add_margin(owner, footer, which)?;
                    Ok(Some(Selection::caret(Pos { para: new, at: 0 })))
                });
                step.map_err(Error::Edit)?;
                self.update();
                made = Some((new, self.doc.steps()));
                new
            }
        };
        self.near = page;
        let at = self.snap(Pos { para: id, at: 0 });
        self.stand(at, at, false);
        self.away = Some(Away { from, made });
        Ok(())
    }

    /// Goes back from a header or footer to the text of the page.
    pub fn leave_margin(&mut self) -> Result<(), Error> {
        let Some(m) = self.margin() else { return Ok(()) };
        let from = self.away.and_then(|a| a.from);
        self.forget_empty()?;
        self.away = None;
        let shows =
            |s: &Session, at: Pos| s.layout().caret(at.para, at.at, false, m.page).is_some_and(|c| c.page == m.page);
        let from = from.filter(|f| self.snapshot().para(f.head.para).is_some());
        // The text that is in sight, if the caret came from somewhere else.
        let there = || self.layout().hit(m.page, 0.0, 0.0, &[Area::Body]).map(|(para, at, _)| Pos { para, at });
        match (from, there()) {
            (Some(f), _) if shows(self, f.head) => self.return_to(f),
            (_, Some(at)) => self.select(at, at),
            (Some(f), None) => self.return_to(f),
            (None, None) => self.go_home(),
        }
        Ok(())
    }

    /// Whether the caret is in a header or footer, even one that does not show any more.
    fn in_margin(&self) -> bool {
        let head = self.selection.head.para;
        let part = |s: &&Arc<Story>| s.para(head).is_some();
        let l = self.layout();
        self.snapshot().body().para(head).is_none()
            && self.snapshot().stories[1..].iter().find(part).is_some_and(|s| {
                let margins = l.sections.iter().flat_map(|x| x.headers.values().chain(x.footers.values()));
                l.shown(head).is_none() || margins.into_iter().any(|m| *m == s.part)
            })
    }

    /// Brings the caret back to the text when what it was in does not show any more.
    pub(crate) fn come_back(&mut self) {
        if self.in_margin() && self.layout().shown(self.selection.head.para).is_none() {
            let from = self.away.take().and_then(|a| a.from).filter(|f| self.layout().shown(f.head.para).is_some());
            match from {
                Some(f) => self.return_to(f),
                None => self.go_home(),
            }
        }
    }

    /// Selects what was selected before, as far as the text is still there.
    fn return_to(&mut self, from: Selection) {
        let anchor = if self.snapshot().para(from.anchor.para).is_some() { from.anchor } else { from.head };
        self.stand(self.snap(anchor), self.snap(from.head), false);
    }

    /// Takes back a header that was made to write in and is still empty.
    fn forget_empty(&mut self) -> Result<(), Error> {
        let made = self.away.as_mut().and_then(|a| a.made.take()).filter(|_| self.in_margin());
        let Some((id, steps)) = made else { return Ok(()) };
        let empty = self.snapshot().para(id).is_some_and(|p| p.is_empty());
        // What can be done again may need it.
        if empty && self.doc.steps() == steps && !self.doc.can_redo() {
            self.doc.withdraw().map_err(Error::Edit)?;
            self.update();
        }
        Ok(())
    }

    // --- Page numbers ---------------------------------------------------------------------------

    /// Puts the page number at the top or bottom of every page of the section, or moves the one
    /// that is there. Another first page stays without, unless its header is being written.
    pub fn number_pages(&mut self, footer: bool, align: Align) -> Result<(), Error> {
        let l = self.layout().clone();
        let section = self.sections_here().start;
        let kinds = match self.margin() {
            Some(m) if m.which == Which::First => vec![Which::First],
            _ if l.formats.even_odd => vec![Which::Default, Which::Even],
            _ => vec![Which::Default],
        };
        let snap = self.snapshot().clone();
        let parts = if footer { &l.sections[section].footers } else { &l.sections[section].headers };
        let stories: Vec<(NodeId, Which, Option<Arc<Story>>)> = kinds
            .into_iter()
            .map(|k| (self.owner(section, footer, k), k, parts.get(&k).and_then(|p| snap.story(p)).cloned()))
            .collect();
        let label = l.pages.get(self.near).map_or("1".into(), |p| p.label.clone());
        let f = l.formats.clone();
        self.dress_near(|e, here| {
            for (owner, which, story) in &stories {
                let at = match story {
                    Some(s) => place_number(e, s, footer, here)?,
                    None => Some(e.add_margin(*owner, footer, *which)?),
                };
                let id = match at {
                    Some(id) => {
                        e.insert_field(Pos { para: id, at: 0 }, "PAGE", &label, None)?;
                        id
                    }
                    // There is a line with nothing but the number already.
                    None => {
                        let line = story.iter().flat_map(|s| s.paras()).find(|p| only_number(p));
                        line.expect("it was found there").id
                    }
                };
                // Older files hold the number in a frame, which has a place of its own.
                let now = e.para(id)?.props.with("framePr", None);
                e.set_props(id, &f.change_para(&f.style_of(&now), None, &now, &ParaChange::Align(align)))?;
            }
            Ok(())
        })
    }

    /// Inserts the page number, or with `total` the number of pages, where the caret is.
    pub fn number_here(&mut self, total: bool) -> Result<(), Error> {
        let l = self.layout().clone();
        let shown = match total {
            true => l.pages.len().to_string(),
            false => l.pages.get(self.near).map_or("1".into(), |p| p.label.clone()),
        };
        self.let_go();
        self.change(|e, at| e.insert_field(at, if total { "NUMPAGES" } else { "PAGE" }, &shown, None))
    }

    /// The headers and footers of the selected sections.
    fn margins_here(&self) -> Vec<Arc<Story>> {
        let sections = &self.layout().sections[self.sections_here()];
        let mut parts: Vec<&String> =
            sections.iter().flat_map(|s| s.headers.values().chain(s.footers.values())).collect();
        parts.sort();
        parts.dedup();
        parts.into_iter().filter_map(|p| self.snapshot().story(p).cloned()).collect()
    }

    /// Whether a header or footer here shows the page number.
    pub fn has_numbers(&self) -> bool {
        self.margins_here().iter().any(|s| s.find_para(|p| numbered(p).then_some(())).is_some())
    }

    /// Takes the page numbers out of the headers and footers of the section.
    pub fn remove_numbers(&mut self) -> Result<(), Error> {
        let stories = self.margins_here();
        self.dress_near(|e, here| stories.iter().try_for_each(|s| clear_numbers(e, s, here)))
    }
}

/// Finds or makes an empty paragraph for a page number. `None` when a line has nothing but the
/// number already.
fn place_number(
    e: &mut Editor,
    story: &Story,
    footer: bool,
    here: &mut Selection,
) -> write_doc::Result<Option<NodeId>> {
    let paras = story.paras();
    if paras.iter().any(|p| only_number(p)) {
        return Ok(None);
    }
    clear_numbers(e, story, here)?;
    if let [p] = paras[..]
        && p.is_empty()
    {
        return Ok(Some(p.id));
    }
    let edge = if footer { story.blocks.last() } else { story.blocks.first() };
    let edge = edge.ok_or_else(|| write_doc::Error::Edit("this part is empty".into()))?.id();
    // It looks like the line next to it.
    let near = if footer { paras.last() } else { paras.first() };
    let style = near.and_then(|p| p.props.get("pStyle")).unwrap_or("");
    let new = e.insert_xml(edge, footer, &format!("<w:p><w:pPr>{style}</w:pPr></w:p>"))?;
    Ok(new.first().copied())
}

/// Takes the page numbers out of a header or footer, and paragraphs too that were there only for them.
/// What is selected there moves with the text.
fn clear_numbers(e: &mut Editor, story: &Story, here: &mut Selection) -> write_doc::Result<()> {
    let own = |b: &Block| if let Block::Para(p) = b { Some(p.id) } else { None };
    let mut left: Vec<NodeId> = story.blocks.iter().filter_map(own).collect();
    for p in story.paras().into_iter().filter(|p| numbered(p)) {
        let mut moved = |f: &dyn Fn(usize) -> Pos| {
            for end in [&mut here.anchor, &mut here.head] {
                if end.para == p.id {
                    *end = f(end.at);
                }
            }
        };
        let at = |at: usize| Pos { para: p.id, at };
        if !only_number(p) {
            for (r, _) in counting(p).into_iter().rev().filter(|f| f.1 == "PAGE") {
                e.delete(at(r.start), at(r.end))?;
                moved(&|i| at(if i >= r.end { i - r.len() } else { i.min(r.start) }));
            }
        } else if left.len() > 1 && left.contains(&p.id) {
            left.retain(|q| *q != p.id);
            moved(&|_| Pos { para: left[0], at: 0 });
            e.remove(p.id)?;
        } else {
            // A story needs a paragraph, and so does what is around this one.
            moved(&|_| at(0));
            e.delete(at(0), at(p.len()))?;
        }
    }
    Ok(())
}
