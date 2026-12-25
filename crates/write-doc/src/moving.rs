//! Moves a part of the text, such as a chapter, to another place. Where a section ends is a property of its
//! last paragraph, so that alone would change pages far from there. Here text that stays keeps its pages,
//! sections that move as a whole take theirs along, and anything else joins the section where it goes.
use crate::{
    Editor, Moved, Pos, Result,
    format::on,
    model::*,
    order,
    page::{Start, Which, set_start},
    section::{begin_like, drop_all, is_reference, same_place},
    xml::{El, parse_fragment},
};
use loro::TreeParentId;
use std::ops::Range;

/// A section as it was before anything moved.
struct Setup {
    own: El,
    /// All headers that it shows, also those of sections before it.
    shown: Vec<El>,
    blocks: Range<usize>,
}

/// Blocks that follow each other in the new order and have the same setup.
struct Stretch {
    of: usize,
    blocks: Vec<usize>,
}

/// Whether an empty paragraph is only there for the end of a section.
fn holds_end(b: &Block) -> bool {
    matches!(b, Block::Para(p) if p.is_empty() && p.props.has("sectPr") && !p.props.has("pBdr"))
}

/// What a mark between two blocks begins or ends: whether it begins it, and its kind and number.
fn mark(b: &Block) -> Option<(bool, String)> {
    let Block::Raw(r) = b else { return None };
    let e = parse_fragment(&r.xml).ok()?;
    let (begins, kind) = match e.name.strip_suffix("Start") {
        Some(kind) => (true, kind),
        None => (false, e.name.strip_suffix("End")?),
    };
    Some((begins, format!("{kind} {}", e.attr("w:id").unwrap_or_default())))
}

/// Where a mark stands: as a block of its own, or in a text.
enum Place {
    Block(NodeId),
    Text(Pos),
}

/// All marks in these blocks that begin something, or else that end it: what they are about, their XML and
/// their places.
fn marks(blocks: &[Block], begins: bool) -> Vec<(String, String, Place)> {
    let mut out = Vec::new();
    for b in blocks {
        match b {
            Block::Raw(r) => {
                let what = mark(b).filter(|m| m.0 == begins).map(|m| m.1);
                out.extend(what.map(|w| (w, r.xml.to_string(), Place::Block(b.id()))));
            }
            Block::Para(p) => {
                let objects = p.spans().filter_map(|(at, r)| Some((at, r.obj.as_ref()?)));
                for (at, o) in objects.filter(|(_, o)| o.kind == ObjKind::Beside) {
                    let name = o.name();
                    let Some(kind) = name.strip_suffix(if begins { "Start" } else { "End" }) else { continue };
                    let id = o.el().and_then(|e| e.attr("w:id").map(String::from)).unwrap_or_default();
                    out.push((format!("{kind} {id}"), o.xml.to_string(), Place::Text(Pos { para: p.id, at })));
                }
            }
            Block::Group(g) => out.extend(marks(&g.kids, begins)),
            Block::Section(_) => {}
        }
    }
    out
}

/// Whether something that marks are about begins, or else ends, in these blocks.
fn has_mark(blocks: &[Block], begins: bool, what: &str) -> bool {
    marks(blocks, begins).iter().any(|m| m.0 == what)
}

/// Whether something can stand before the block `to` without getting into a field, such as a table of contents,
/// of which the text is not there to stay.
pub fn between_fields(blocks: &[Block], to: usize) -> bool {
    whole_fields(&blocks[..to]) || !whole_fields(blocks)
}

/// Whether a part can go elsewhere: no field goes on around it, or begins or ends in it alone.
pub fn stands_alone(blocks: &[Block], part: Range<usize>) -> bool {
    between_fields(blocks, part.start) && whole_fields(&blocks[part])
}

/// The same part with the marks around it that are about nothing else, and without those at its end that are
/// about what follows.
fn with_marks(blocks: &[Block], part: Range<usize>) -> Range<usize> {
    let Range { mut start, mut end } = part;
    let begins = |n: usize| mark(&blocks[n]).filter(|m| m.0).map(|m| m.1);
    while end > start && begins(end - 1).is_some() {
        end -= 1;
    }
    let mut first = start;
    while first > 0 && begins(first - 1).is_some() {
        first -= 1;
    }
    let ends = |n: usize| blocks.get(n).and_then(mark).filter(|m| !m.0).map(|m| m.1);
    while ends(end).is_some_and(|m| has_mark(&blocks[first..end], true, &m)) {
        end += 1;
    }
    while start > 0 && begins(start - 1).is_some_and(|m| has_mark(&blocks[start..end], false, &m)) {
        start -= 1;
    }
    start..end
}

/// The place for a part that goes before the block `to`: outside of what marks there are about, unless the part
/// is in that as well.
fn between_marks(blocks: &[Block], part: &Range<usize>, mut to: usize) -> usize {
    let passed = |to: usize| part.end.min(to)..part.start.max(to);
    while let Some((false, m)) = blocks.get(to).and_then(mark) {
        if to < part.end || !has_mark(&blocks[passed(to)], true, &m) {
            break;
        }
        to += 1;
    }
    while let Some((true, m)) = to.checked_sub(1).and_then(|n| mark(&blocks[n])) {
        if to <= part.start && !has_mark(&blocks[passed(to)], false, &m) {
            break;
        }
        to -= 1;
    }
    to
}

/// Whether every field that begins in these blocks ends there too, and the other way around.
fn whole_fields(blocks: &[Block]) -> bool {
    let mut depth = 0i32;
    let mut whole = true;
    let mut look = |p: &std::sync::Arc<Para>| {
        for o in p.runs.iter().filter_map(|r| r.obj.as_ref()).filter(|o| o.name() == "w:fldChar") {
            depth += o.nests();
            whole &= depth >= 0;
        }
    };
    blocks.iter().for_each(|b| b.each_para(&mut look));
    whole && depth == 0
}

/// A setup without what says how the section begins.
fn pages(s: &Setup) -> El {
    let mut e = s.own.clone();
    begin_like(&mut e, &El::new("w:sectPr"));
    drop_all(&mut e, |k| is_reference(k) || k.name == "w:sectPrChange");
    e
}

fn start_of(s: &Setup) -> Start {
    Start::of(s.own.get("w:type").and_then(El::val))
}

/// The section that a block is in.
fn section_of(setups: &[Setup], block: usize) -> usize {
    setups.iter().position(|s| s.blocks.contains(&block)).unwrap_or(setups.len() - 1)
}

/// Whether one section could go on as the other without a difference.
fn alike(a: &Setup, b: &Setup) -> bool {
    let begins = |s: &Setup| {
        let number = s.own.get("w:pgNumType").is_some_and(|e| e.attr("w:start").is_some());
        number || on(s.own.get("w:titlePg")) == Some(true)
    };
    let same = |x: &[El], y: &[El]| x.iter().all(|r| y.contains(r));
    !begins(b) && same(&a.shown, &b.shown) && same(&b.shown, &a.shown) && pages(a) == pages(b)
}

impl Editor<'_> {
    /// Moves a part of the body before another block, or to the end. Returns whether that can be: half of a
    /// field stays where it is.
    pub fn move_blocks(&mut self, part: Range<usize>, to: usize, moved: &mut Vec<Moved>) -> Result<bool> {
        self.put_blocks(part, Some(to), moved)
    }

    /// Takes a part of the body away, with the sections that are all in it.
    pub fn remove_blocks(&mut self, part: Range<usize>) -> Result<bool> {
        self.put_blocks(part, None, &mut Vec::new())
    }

    fn put_blocks(&mut self, part: Range<usize>, to: Option<usize>, moved: &mut Vec<Moved>) -> Result<bool> {
        let snap = self.snapshot().clone();
        let all = &snap.body().blocks;
        let last = all.len() - usize::from(matches!(all.last(), Some(Block::Section(_))));
        let blocks = &all[..last];
        if part.is_empty() || part.end > last || !whole_fields(&blocks[part.clone()]) {
            return Ok(part.is_empty());
        }
        let setups = self.setups(blocks)?;
        let section = |n: usize| section_of(&setups, n);
        let mut part = with_marks(blocks, part);
        if part.is_empty() {
            return Ok(true);
        }
        // What is there for the end of a section is no part of the text before it.
        let (a, z) = (section(part.start), section(part.end - 1));
        if a == z && part.start > setups[a].blocks.start && part.len() > 1 && holds_end(&blocks[part.end - 1]) {
            part.end -= 1;
        }
        let Some(to) = to else {
            let mut stretches = new_order(&setups, &part, None, last);
            if !stretches.iter().flat_map(|s| &s.blocks).any(|n| blocks[*n].is_text()) {
                // A text has at least one paragraph.
                self.insert_xml(blocks[part.start].id(), false, "<w:p/>")?;
                stretches = vec![Stretch { of: z, blocks: stretches.into_iter().flat_map(|s| s.blocks).collect() }];
            }
            for b in &blocks[part] {
                self.remove(b.id())?;
            }
            self.set_up(blocks, &setups, &stretches)?;
            return Ok(true);
        };
        let to = between_marks(blocks, &part, to.min(last));
        if !between_fields(blocks, to) {
            return Ok(false);
        }
        if !(part.start..=part.end).contains(&to) {
            let stretches = new_order(&setups, &part, Some(to), last);
            let (first, second) =
                if to > part.end { (part.clone(), part.end..to) } else { (to..part.start, part.clone()) };
            self.reorder(blocks, part, to)?;
            let gone = self.begin_again(&blocks[first], &blocks[second], moved)?;
            self.set_up(blocks, &setups, &stretches)?;
            for id in gone {
                self.remove(id)?;
            }
        }
        Ok(true)
    }

    /// Two parts have changed places. What began in the first and ended in the second begins with the second
    /// now, or it would end before it begins. Returns the blocks that have to go for it.
    fn begin_again(&mut self, first: &[Block], second: &[Block], moved: &mut Vec<Moved>) -> Result<Vec<NodeId>> {
        let mut gone = Vec::new();
        for (what, xml, place) in marks(first, true).into_iter().rev() {
            if !has_mark(second, false, &what) {
                continue;
            }
            self.insert_xml(second[0].id(), false, &xml)?;
            match place {
                Place::Block(id) => gone.push(id),
                Place::Text(at) => {
                    self.take_object(at)?;
                    moved.push(Moved::Text { at, old: 1, new: 0 });
                }
            }
        }
        Ok(gone)
    }

    fn setups(&mut self, blocks: &[Block]) -> Result<Vec<Setup>> {
        let mut out: Vec<Setup> = Vec::new();
        let mut from = 0;
        let mut add = |own: El, blocks: Range<usize>| {
            let mut shown: Vec<El> = out.last().map_or(vec![], |s| s.shown.clone());
            for r in own.els().filter(|r| is_reference(r)) {
                shown.retain(|s| !same_place(s, r));
                shown.push(r.clone());
            }
            out.push(Setup { own, shown, blocks });
        };
        for (n, b) in blocks.iter().enumerate() {
            let mut end = None;
            b.each_para(&mut |p| end = p.props.el("sectPr").or(end.take()));
            if let Some(e) = end {
                add(e, from..n + 1);
                from = n + 1;
            }
        }
        let end = self.last_block(blocks[0].id())?;
        add(self.setup_of(end)?, from..blocks.len());
        Ok(out)
    }

    /// Puts the nodes in their new order. Moving a part down is the same as moving what it passes up, so only
    /// the smaller of both has to move.
    fn reorder(&mut self, blocks: &[Block], part: Range<usize>, to: usize) -> Result<()> {
        let passed = if to > part.end { part.end..to } else { to..part.start };
        let (moved, to) = match passed.len() < part.len() {
            true => (passed.clone(), if to > part.end { part.start } else { part.end }),
            false => (part, to),
        };
        let (tree, first) = self.node(blocks[moved.start].id())?;
        let nodes = blocks[moved.clone()].iter().map(|b| Ok(self.node(b.id())?.1)).collect::<Result<Vec<_>>>()?;
        let now = tree.children(TreeParentId::Root).unwrap_or_default();
        let from = now.iter().position(|n| *n == first).unwrap_or(0);
        // The place of the first one, once they have left.
        for (i, node) in nodes.into_iter().enumerate() {
            let at = if to > moved.start { from + (to - moved.start) - 1 } else { from - (moved.start - to) + i };
            tree.mov_to(node, TreeParentId::Root, at)?;
        }
        Ok(())
    }

    /// Lets sections end where they do in the new order, and nowhere else.
    fn set_up(&mut self, blocks: &[Block], setups: &[Setup], stretches: &[Stretch]) -> Result<()> {
        // Each paragraph that ended a section, the block that it is in, and whether that is all there is between
        // two ends now: a section has some text, if only an empty paragraph.
        let mut ends = Vec::new();
        for s in stretches {
            let all = s.blocks.iter().map(|n| &blocks[*n]).filter(|b| b.is_text());
            let alone = all.clone().count() == 1;
            for b in all {
                ends.extend(b.find_para(&mut |p| p.props.has("sectPr").then_some(p.id)).map(|p| (b, p, alone)));
            }
        }
        let mut held = Vec::new();
        let mut shown: Vec<El> = Vec::new();
        let mut empty = Vec::new();
        for (i, s) in stretches.iter().enumerate() {
            let setup = &setups[s.of];
            let mut own = setup.own.clone();
            if stretches[..i].iter().any(|b| b.of == s.of) {
                // It goes on after what is between its parts now.
                begin_like(&mut own, &El::new("w:sectPr"));
                drop_all(&mut own, is_reference);
                let before = stretches[i - 1].of;
                let next = match setups.iter().find(|k| k.blocks.start == s.blocks[0]) {
                    Some(k) => start_of(k),
                    None if start_of(&setups[before]) == Start::Continuous => Start::Continuous,
                    None => Start::NextPage,
                };
                set_start(&mut own, next);
            }
            for r in &setup.shown {
                if !own.els().any(|k| same_place(k, r)) && !shown.contains(r) {
                    order::place(&mut own, r.clone(), order::SECTPR);
                }
            }
            let gone = |r: &El| !setup.shown.iter().any(|k| same_place(k, r));
            let without: Vec<El> = shown.iter().filter(|r| gone(r)).cloned().collect();
            shown = setup.shown.clone();
            let last = i + 1 == stretches.len();
            let end = if last { self.last_block(blocks[0].id())? } else { self.holder(blocks, s, &ends)? };
            held.push(end);
            // What is the same as before is not written anew.
            if last && self.setup_of(end)? != own {
                self.change_setup(end, |e| {
                    *e = own;
                    Ok(())
                })?;
            } else if !last && self.para(end)?.props.el("sectPr").as_ref() != Some(&own) {
                self.set_prop(end, "sectPr", Some(&own.to_string()))?;
            }
            empty.extend(without.into_iter().map(|r| (end, r)));
        }
        for (b, para, alone) in ends.iter().filter(|e| !held.contains(&e.1)) {
            self.set_prop(*para, "sectPr", None)?;
            if !alone && holds_end(b) && self.can_go(*para)? {
                self.remove(*para)?;
            }
        }
        // The last section is set up by the end of the document, which has to come after all of the text.
        for (end, r) in empty {
            self.add_margin(end, r.name == crate::section::reference(true), Which::of(r.attr("w:type")))?;
        }
        let last = stretches.last().and_then(|s| s.blocks.iter().rev().map(|n| &blocks[*n]).find(|b| b.is_text()));
        last.map_or(Ok(()), |b| self.end_with_text(b))
    }

    /// The paragraph that ends a stretch of blocks.
    fn holder(&mut self, blocks: &[Block], s: &Stretch, ends: &[(&Block, NodeId, bool)]) -> Result<NodeId> {
        let last = s.blocks.iter().rev().map(|n| &blocks[*n]).find(|b| b.is_text());
        let last = last.unwrap_or(&blocks[s.blocks[0]]);
        if let Some((_, end, _)) = ends.iter().find(|e| e.0.id() == last.id()) {
            return Ok(*end);
        }
        match last {
            // An empty one would lose its room on the page.
            Block::Para(p) if !p.is_empty() => Ok(p.id),
            _ => Ok(self.insert_xml(last.id(), true, "<w:p/>")?[0]),
        }
    }

    /// Whether nothing is missed when an empty paragraph goes. Two tables would become one without it, and the
    /// text ends with a paragraph.
    fn can_go(&mut self, para: NodeId) -> Result<bool> {
        let (before, after) = (self.neighbour(para, false)?, self.neighbour(para, true)?);
        let is_para = |e: &Self, b: Option<NodeId>| b.map_or(Ok(false), |b| e.is_para(b));
        Ok(is_para(self, before)? || is_para(self, after)?)
    }

    /// Text that ends with a table gets a paragraph after it, as Word wants it.
    fn end_with_text(&mut self, last: &Block) -> Result<()> {
        if matches!(last, Block::Group(g) if g.kind == GroupKind::Table) && self.neighbour(last.id(), true)?.is_none() {
            self.insert_xml(last.id(), true, "<w:p/>")?;
        }
        Ok(())
    }
}

/// The blocks as they follow each other afterwards, by what their pages look like.
fn new_order(setups: &[Setup], part: &Range<usize>, to: Option<usize>, last: usize) -> Vec<Stretch> {
    let section = |n: usize| section_of(setups, n);
    let rest = |r: Range<usize>| r.filter(|n| !part.contains(n));
    // Without a place, the part is no more.
    let moved = if to.is_some() { part.clone() } else { 0..0 };
    let to = to.unwrap_or(part.start);
    let (before, after) = (rest(0..to), rest(to..last));
    let (above, below) = (before.clone().next_back().map(section), after.clone().next().map(section));
    let (a, z) = (section(part.start), section(part.end - 1));
    let (first_whole, last_whole) = (setups[a].blocks.start == part.start, setups[z].blocks.end == part.end);
    let of = |n: usize| match section(n) {
        s if a == z && !(first_whole && last_whole) => {
            if [above, below].contains(&Some(s)) {
                s
            } else {
                below.or(above).unwrap_or(s)
            }
        }
        s if a != z && s == a && !first_whole => above.unwrap_or(s),
        s if a != z && s == z && !last_whole => below.unwrap_or(s),
        s => s,
    };
    let all = before.map(|n| (n, section(n))).chain(moved.map(|n| (n, of(n))));
    // A break inside the part goes with it, even when it is the same on both sides there.
    let begins = |n: usize| part.contains(&n) && n > part.start && setups[section(n)].blocks.start == n;
    let mut out: Vec<Stretch> = Vec::new();
    for (n, s) in all.chain(after.map(|n| (n, section(n)))) {
        match out.last_mut() {
            Some(l) if l.of == s && !begins(n) => l.blocks.push(n),
            _ => out.push(Stretch { of: s, blocks: vec![n] }),
        }
    }
    // Where the part was, the text around it is one again when all breaks between went with it.
    let cut = |x: &Stretch, y: &Stretch| {
        let (end, start) = (x.blocks.last().unwrap_or(&0) + 1, y.blocks[0]);
        end == part.start && start == part.end && setups[x.of].blocks.end > end && setups[y.of].blocks.start < start
    };
    let gap = (1..out.len()).find(|i| cut(&out[i - 1], &out[*i]));
    if let Some(i) = gap.filter(|i| alike(&setups[out[i - 1].of], &setups[out[*i].of])) {
        let more = out.remove(i).blocks;
        out[i - 1].blocks.extend(more);
    }
    out
}
