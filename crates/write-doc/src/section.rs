//! Where sections end. A section is set up by what its end holds, and shows the headers of the one before
//! it where it has none of its own. So a break that comes or goes would change pages far from it. Here
//! it changes no more than it has to: what says how a section begins stays with its beginning, and
//! headers that others follow are handed on.
use crate::{
    Editor, Result,
    edit::{Pos, Selection},
    format::on,
    model::NodeId,
    order,
    page::{Start, Which, Widths, part, set_start},
    store::{Item, items_of},
    xml::{El, Node},
};

/// Whose pages are kept when two sections become one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    First,
    /// This is what Word does.
    Second,
}

/// The name of the element that says which header or footer a section shows.
pub(crate) fn reference(footer: bool) -> &'static str {
    if footer { "w:footerReference" } else { "w:headerReference" }
}

pub(crate) fn is_reference(e: &El) -> bool {
    [true, false].map(reference).contains(&e.name.as_str())
}

pub(crate) fn drop_all(s: &mut El, gone: impl Fn(&El) -> bool) {
    s.kids.retain(|k| !matches!(k, Node::El(e) if gone(e)));
}

/// Whether both say what is shown in the same place, on the same pages of a section.
pub(crate) fn same_place(a: &El, b: &El) -> bool {
    a.name == b.name && Which::of(a.attr("w:type")) == Which::of(b.attr("w:type"))
}

/// Gives a section the headers of another one, where it has none of its own.
fn fill(s: &mut El, from: &El) {
    for r in from.els().filter(|r| is_reference(r)) {
        if !s.els().any(|k| same_place(k, r)) {
            order::place(s, r.clone(), order::SECTPR);
        }
    }
}

/// Takes over how another section begins: where, with which header, and with which number.
pub(crate) fn begin_like(s: &mut El, first: &El) {
    for name in ["w:type", "w:titlePg"] {
        drop_all(s, |e| e.name == name);
        if let Some(e) = first.get(name) {
            order::place(s, e.clone(), order::SECTPR);
        }
    }
    match first.get("w:pgNumType").and_then(|e| e.attr("w:start")) {
        Some(n) => part(s, "w:pgNumType").set("w:start", n),
        None => {
            if let Some(e) = s.get_mut("w:pgNumType") {
                e.unset("w:start");
            }
            drop_all(s, |e| e.name == "w:pgNumType" && e.attrs.is_empty());
        }
    }
}

/// Whether the pages of two sections look the same and are counted on, with the second one having no headers of its
/// own. How the first one begins is no part of that.
pub(crate) fn same_pages(first: &El, second: &El) -> bool {
    const PARTS: [&str; 9] =
        ["pgSz", "pgMar", "pgBorders", "lnNumType", "cols", "vAlign", "textDirection", "bidi", "docGrid"];
    let of = |e: &El, name: &str| e.get(&format!("w:{name}")).map(El::to_string);
    let mut numbers = first.get("w:pgNumType").cloned().unwrap_or_else(|| El::new("w:pgNumType"));
    numbers.unset("w:start");
    let counted_on = second.get("w:pgNumType").map_or(numbers.attrs.is_empty(), |e| *e == numbers);
    // A first page of its own is one of the first section alone, unless the second one has that too.
    let titled = |e: &El| on(e.get("w:titlePg")) == Some(true);
    let alike = titled(first) || !titled(second);
    counted_on
        && alike
        && !second.els().any(is_reference)
        && PARTS.iter().all(|name| of(first, name) == of(second, name))
}

impl Editor<'_> {
    /// Ends the section at `at`, a place in a paragraph of the body. Returns where the next one begins.
    pub fn break_section(&mut self, at: Pos, start: Start) -> Result<Pos> {
        let p = self.para(at.para)?;
        // Between two paragraphs, the first of them can hold the break.
        if at.at == 0 {
            let holder = match self.neighbour(at.para, false)? {
                Some(before) if self.can_end(before)? => before,
                _ => self.insert_xml(at.para, false, "<w:p/>")?[0],
            };
            self.end_section(holder, at.para, start)?;
            return Ok(at);
        }
        let after = self.neighbour(at.para, true)?;
        let next = match after {
            Some(next) if at.at == p.len() && !p.props.has("sectPr") && self.is_para(next)? => {
                Pos { para: next, at: 0 }
            }
            _ => self.split(at)?,
        };
        self.end_section(at.para, next.para, start)?;
        Ok(next)
    }

    /// Whether a block can be made the end of a section. An empty paragraph would lose its room on the page,
    /// and go when the sections are joined again.
    fn can_end(&mut self, block: NodeId) -> Result<bool> {
        Ok(self.is_para(block)? && !self.ends_section(block)? && !self.para(block)?.is_empty())
    }

    /// Makes a section end after a block of the body. For a table, a new paragraph below does that. When
    /// the section ended there already, nothing changes.
    pub fn end_after(&mut self, block: NodeId, start: Start) -> Result<()> {
        let Some(next) = self.neighbour(block, true)? else { return Ok(()) };
        if self.ends_section(block)? {
            return Ok(());
        }
        let holder = if self.can_end(block)? { block } else { self.insert_xml(block, true, "<w:p/>")?[0] };
        self.end_section(holder, next, start)
    }

    /// Makes a section end with this paragraph of the body, which may be empty.
    pub fn end_with(&mut self, para: NodeId, start: Start) -> Result<()> {
        match self.neighbour(para, true)? {
            Some(next) if !self.ends_section(para)? => self.end_section(para, next, start),
            _ => Ok(()),
        }
    }

    /// The paragraph is the last one of its section from now on. What follows it goes on as before.
    fn end_section(&mut self, last: NodeId, next: NodeId, start: Start) -> Result<()> {
        let mut first = El::new("w:sectPr");
        let end = self.section_end(next)?;
        self.change_setup(end, |rest| {
            first = rest.clone();
            drop_all(&mut first, |e| e.name == "w:sectPrChange");
            drop_all(rest, is_reference);
            begin_like(rest, &El::new("w:sectPr"));
            set_start(rest, start);
            Ok(())
        })?;
        self.set_prop(last, "sectPr", Some(&first.to_string()))
    }

    /// Takes away the end of a section, which goes by that end. It is one with the next one then. Returns
    /// whether the paragraph went too, as one does that was there only for the end.
    pub fn join_sections(&mut self, first: NodeId, keep: Keep) -> Result<bool> {
        let p = self.para(first)?;
        let next = self.neighbour(first, true)?.filter(|_| p.props.has("sectPr"));
        self.unite_sections(first, keep)?;
        let Some(next) = next else { return Ok(false) };
        // Two tables would become one without a paragraph between them.
        let before = self.neighbour(first, false)?;
        let apart = self.is_para(next)? || before.map_or(Ok(true), |b| self.is_para(b))?;
        let goes = p.is_empty() && !p.props.has("pBdr") && apart;
        if goes {
            self.remove(first)?;
        }
        Ok(goes)
    }

    /// The same, and all paragraphs stay.
    pub fn unite_sections(&mut self, first: NodeId, keep: Keep) -> Result<()> {
        let end = self.para(first)?.props.el("sectPr");
        let (Some(head), Some(next)) = (end, self.neighbour(first, true)?) else { return Ok(()) };
        let second = self.section_end(next)?;
        let mut tail = El::new("w:sectPr");
        self.change_setup(second, |e| {
            tail = e.clone();
            if keep == Keep::First {
                *e = head.clone();
            }
            begin_like(e, &head);
            if keep == Keep::Second {
                fill(e, &head);
            }
            Ok(())
        })?;
        // Sections below may go on with headers that are no more.
        if keep == Keep::First
            && tail.els().any(is_reference)
            && let Some(below) = self.neighbour(second, true)?
        {
            let third = self.section_end(below)?;
            self.change_setup(third, |e| {
                fill(e, &tail);
                Ok(())
            })?;
        }
        self.set_prop(first, "sectPr", None)
    }

    /// Deletes what a selection takes from one section into another, which stay apart. The first one ends
    /// where the selection begins from now on: at `from`, in a paragraph of the text itself. Returns where
    /// it was.
    pub fn delete_apart(&mut self, from: Pos, to: Pos) -> Result<Pos> {
        // Whole paragraphs leave none behind when the one before them can hold the break.
        let whole = from.at == 0 && to.at == 0;
        let before = match self.neighbour(from.para, false)? {
            Some(b) if whole && self.can_end(b)? => Some(b),
            _ => None,
        };
        let (holder, end) = (before.unwrap_or(from.para), self.section_end(from.para)?);
        if end != holder {
            let setup = self.para(end)?.props.get("sectPr").map(str::to_string);
            self.set_prop(holder, "sectPr", setup.as_deref())?;
            self.set_prop(end, "sectPr", None)?;
        }
        if !self.in_text(to.para)? {
            return self.delete_chosen(Selection { anchor: from, head: to });
        }
        let blocks = self.snapshot().body().blocks.clone();
        let (at, after) = self.empty_between(&blocks, from, to)?;
        let at = self.gather(at, to.para, after)?;
        if before.is_some() {
            let left = items_of(&self.para(from.para)?, 0).into_iter().filter(Item::of_field).collect::<Vec<_>>();
            self.remove(from.para)?;
            return self.insert_items(to, &left);
        }
        Ok(at)
    }

    /// Makes room at a place in the text for some that has sections of its own, so that the pages around it
    /// stay as they are. Returns where the text goes, and the headers that show there.
    pub(crate) fn part_for_sections(&mut self, at: Pos, first: &El) -> Result<(Pos, Vec<El>)> {
        let headers = self.headers_at(at.para)?;
        if at.at == 0 && self.begins_section(at.para)? {
            return Ok((at, headers));
        }
        // Columns on a page go on there.
        let start = match Start::of(first.get("w:type").and_then(El::val)) {
            Start::Continuous => Start::Continuous,
            _ => Start::NextPage,
        };
        Ok((self.break_section(at, start)?, headers))
    }

    /// What the section of a block shows as headers and footers, also when an earlier one has set that.
    fn headers_at(&mut self, block: NodeId) -> Result<Vec<El>> {
        let mut out = El::new("w:sectPr");
        let end = self.section_end(block)?;
        for b in self.before(block)?.into_iter().rev() {
            if let Some(end) = self.end_in(b)? {
                self.para(end)?.props.el("sectPr").iter().for_each(|s| fill(&mut out, s));
            }
        }
        self.change_setup(end, |own| {
            drop_all(&mut out, |r| own.els().any(|o| same_place(o, r)));
            fill(&mut out, own);
            Ok(())
        })?;
        Ok(out.els().cloned().collect())
    }

    /// Lets the pages after some new sections go on showing these headers, whatever the new ones show.
    pub(crate) fn keep_headers(&mut self, block: NodeId, headers: &[El], new: &[El]) -> Result<()> {
        let end = self.section_end(block)?;
        for r in new.iter().flat_map(El::els).filter(|r| is_reference(r)) {
            let mut own = false;
            self.change_setup(end, |e| {
                own = e.els().any(|k| same_place(k, r));
                if let Some(h) = headers.iter().find(|h| same_place(h, r)).filter(|_| !own) {
                    order::place(e, h.clone(), order::SECTPR);
                    own = true;
                }
                Ok(())
            })?;
            if !own {
                self.add_margin(end, r.name == reference(true), Which::of(r.attr("w:type")))?;
            }
        }
        Ok(())
    }

    /// Text has gone, and the ends of some sections with it. `before` is what is left before it, and
    /// `after` is what follows.
    pub(crate) fn hand_on(&mut self, lost: &[El], before: NodeId, after: NodeId) -> Result<()> {
        let Some(first) = lost.first() else { return Ok(()) };
        // A section of which nothing is left takes how it began with it.
        let begun = self.begun(before)?;
        let next = self.section_end(after)?;
        self.change_setup(next, |e| {
            if begun {
                begin_like(e, first);
            }
            lost.iter().rev().for_each(|l| fill(e, l));
            Ok(())
        })
    }

    /// Whether there is anything in the section up to a block of the body, with that block.
    fn begun(&mut self, block: NodeId) -> Result<bool> {
        let block = self.top(block)?;
        if self.ends_section(block)? {
            return Ok(false);
        }
        if !self.is_para(block)? || !self.para(block)?.is_empty() {
            return Ok(true);
        }
        Ok(match self.neighbour(block, false)? {
            Some(before) => !self.ends_section(before)?,
            None => false,
        })
    }

    fn ends_section(&mut self, block: NodeId) -> Result<bool> {
        self.end_in(block).map(|end| end.is_some())
    }

    pub(crate) fn begins_section(&mut self, block: NodeId) -> Result<bool> {
        match self.neighbour(block, false)? {
            Some(before) => self.ends_section(before),
            None => Ok(true),
        }
    }

    /// The ends of all sections, in the body that holds this node.
    pub(crate) fn sections(&mut self, near: NodeId) -> Result<Vec<NodeId>> {
        let block = self.top(near)?;
        let mut out = Vec::new();
        let blocks = [self.before(block)?, vec![block], self.after(block)?].concat();
        for b in &blocks {
            out.extend(self.end_in(*b)?);
        }
        let last = self.last_block(block)?;
        if !out.contains(&last) {
            out.push(last);
        }
        Ok(out)
    }

    /// The node that ends the section of a block in the body.
    pub fn section_end(&mut self, block: NodeId) -> Result<NodeId> {
        let block = self.top(block)?;
        for b in std::iter::once(block).chain(self.after(block)?) {
            if let Some(end) = self.end_in(b)? {
                return Ok(end);
            }
        }
        self.last_block(block)
    }

    /// How many columns the text around a block of the body has.
    pub(crate) fn columns_at(&mut self, block: NodeId) -> Result<usize> {
        let end = self.section_end(block)?;
        Ok(Widths::of(&self.setup_of(end)?).count())
    }

    /// Gives a section a header or footer of its own that begins as a copy of another part, or empty.
    /// Returns its first block.
    pub fn own_margin(&mut self, section: NodeId, footer: bool, which: Which, like: Option<&str>) -> Result<NodeId> {
        let Some(part) = like else { return self.add_margin(section, footer, which) };
        let (rel, first) = self.copy_story(part, if footer { "footer" } else { "header" })?;
        self.refer(section, footer, which, Some(&rel))?;
        Ok(first)
    }

    /// Makes a section show the header or footer of the one before it.
    pub fn link_margin(&mut self, section: NodeId, footer: bool, which: Which) -> Result<()> {
        self.refer(section, footer, which, None)
    }

    /// Says which part a section shows as its header or footer. Without one, that is what the section
    /// before it shows.
    pub(crate) fn refer(&mut self, section: NodeId, footer: bool, which: Which, rel: Option<&str>) -> Result<()> {
        let name = reference(footer);
        self.change_setup(section, |e| {
            drop_all(e, |k| k.name == name && Which::of(k.attr("w:type")) == which);
            if let Some(rel) = rel {
                order::place(e, El::new(name).with("w:type", which.name()).with("r:id", rel), order::SECTPR);
            }
            Ok(())
        })
    }
}
