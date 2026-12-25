//! Bookmarks: names for parts of the text, which references lead to.
use crate::{
    Editor, Moved, Pos, Result, Snapshot,
    field::{Bookmark, Mark, bookmarks},
    model::{Block, IdMap, NodeId, ObjKind, Para},
    xml::{El, parse_fragment},
};
use std::ops::Range;

/// How long a name can be in Word.
const LONGEST: usize = 40;

/// Whether Word takes this as the name of a bookmark.
pub fn is_bookmark_name(name: &str) -> bool {
    let fits = |(n, c): (usize, char)| c == '_' || c.is_alphabetic() || n > 0 && c.is_alphanumeric();
    !name.is_empty() && name.chars().count() <= LONGEST && name.chars().enumerate().all(fits)
}

/// What stands before and after the text of a bookmark in the file.
pub(crate) fn marks_of(name: &str, id: u64) -> (String, String) {
    let start = El::new("w:bookmarkStart").with("w:id", id.to_string()).with("w:name", name);
    (start.to_string(), El::new("w:bookmarkEnd").with("w:id", id.to_string()).to_string())
}

/// One half of a bookmark.
struct Half {
    spot: Spot,
    id: String,
    /// That which begins it has the name.
    name: Option<String>,
}

enum Spot {
    In(Pos),
    /// Between paragraphs, where it is a block of its own.
    Between(NodeId),
}

fn half(xml: &str, spot: Spot) -> Option<Half> {
    let e = xml.starts_with("<w:bookmark").then(|| parse_fragment(xml).ok()).flatten()?;
    let name = (e.name == "w:bookmarkStart").then(|| e.attr("w:name").unwrap_or_default().to_string());
    Some(Half { spot, id: e.attr("w:id").unwrap_or_default().into(), name })
}

/// The halves of bookmarks in a paragraph, with where they stand.
fn halves(p: &Para) -> impl Iterator<Item = (usize, Half)> {
    p.spans().filter_map(|(at, r)| Some((at, half(&r.obj.as_ref()?.xml, Spot::In(Pos { para: p.id, at }))?)))
}

fn halves_in(blocks: &[Block], out: &mut Vec<Half>) {
    for b in blocks {
        match b {
            Block::Para(p) => out.extend(halves(p).map(|h| h.1)),
            Block::Group(g) => halves_in(&g.kids, out),
            Block::Raw(r) | Block::Section(r) => out.extend(half(&r.xml, Spot::Between(r.id))),
        }
    }
}

impl Snapshot {
    /// All bookmarks outside of text boxes, as they come in the text.
    pub fn bookmarks(&self) -> Vec<Bookmark> {
        let mut out: Vec<Bookmark> = self.stories.iter().flat_map(|s| bookmarks(&s.blocks).into_values()).collect();
        let mut order: IdMap<usize> = IdMap::default();
        for p in self.stories.iter().flat_map(|s| s.paras()) {
            order.insert(p.id, order.len());
        }
        out.sort_by(|a, b| {
            let place = |m: &Bookmark| (order.get(&m.range.start.para).copied(), m.range.start.at);
            place(a).cmp(&place(b)).then_with(|| a.name.cmp(&b.name))
        });
        out
    }
}

impl Para {
    fn is_half(&self, at: usize) -> bool {
        self.run_at(at).and_then(|r| r.obj.as_ref()).is_some_and(|o| o.name().starts_with("w:bookmark"))
    }

    /// Where text goes that is typed in the place of a part of it, or at a caret. The bookmarks around exactly that
    /// part are about the new text then. Those around the whole paragraph, as references to headings have them, are
    /// also about what is written before or after the rest.
    pub fn typing_place(&self, range: Range<usize>) -> Range<usize> {
        let all: Vec<(usize, Half)> = halves(self).collect();
        if all.is_empty() {
            return range;
        }
        let gap = |at: usize| {
            let before = (0..at).rev().take_while(|i| self.is_half(*i)).count();
            at - before..at + (at..self.len()).take_while(|i| self.is_half(*i)).count()
        };
        let end_of = |at: usize, h: &Half| all.iter().find(|(z, e)| *z > at && e.name.is_none() && e.id == h.id);
        let begun = all.iter().filter_map(|(at, h)| Some((*at, h.name.as_ref()?, end_of(*at, h).map(|e| e.0))));
        let (first, last) = (gap(range.start), gap(range.end));
        let mut out = range.clone();
        if !range.is_empty() {
            for (at, _, end) in begun.filter(|b| first.contains(&b.0)) {
                if let Some(end) = end.filter(|e| last.contains(e)) {
                    out = out.start.max(at + 1)..out.end.min(end);
                }
            }
            return out;
        }
        let whole = gap(0);
        // The number of a caption ends with its field, and what comes after that is another thing.
        let after_field = last.start > 0
            && self
                .run_at(last.start - 1)
                .is_some_and(|r| r.obj.as_ref().is_some_and(|o| matches!(o.mark(), Some(Mark::End | Mark::SimpleEnd))));
        let mut at = range.start;
        for (from, name, end) in begun.filter(|b| whole.contains(&b.0)) {
            let ends_here = end.filter(|e| first.contains(e));
            at = match ends_here {
                // A place without text has a name of its own, but one that Write or Word gave is about the paragraph.
                Some(_) if first.contains(&from) => {
                    if name.starts_with('_') {
                        at.max(from + 1)
                    } else {
                        at
                    }
                }
                Some(end) if first.end == self.len() && !after_field => at.min(end),
                None if first.contains(&from) => at.max(from + 1),
                _ => at,
            };
        }
        at..at
    }
}

/// The numbers and names of bookmarks that nothing has yet.
pub(crate) struct Free {
    id: u64,
    name: u64,
    begins: &'static str,
}

impl Free {
    /// The names begin like this, with a number after it.
    pub fn new(snap: &Snapshot, begins: &'static str) -> Free {
        fn look(e: &El, free: &mut Free) {
            if e.name == "w:bookmarkStart" {
                // Larger numbers than these are no work of Word, and would leave no room for the next one.
                let number = |v: &str| v.parse().ok().filter(|n| *n < 1 << 31);
                let id = e.attr("w:id").and_then(number);
                let name = e.attr("w:name").and_then(|v| number(v.strip_prefix(free.begins)?));
                (free.id, free.name) = (free.id.max(id.unwrap_or(0)), free.name.max(name.unwrap_or(0)));
            }
            e.els().for_each(|k| look(k, free));
        }
        let mut free = Free { id: 0, name: 200_000_000, begins };
        for s in &snap.stories {
            s.each_xml(&mut |xml| {
                if let Some(e) = xml.contains("<w:bookmarkStart").then(|| parse_fragment(xml).ok()).flatten() {
                    look(&e, &mut free);
                }
            });
        }
        free
    }

    /// The next name and the number that goes with it.
    pub fn take(&mut self) -> (String, u64) {
        (self.id, self.name) = (self.id + 1, self.name + 1);
        (format!("{}{}", self.begins, self.name), self.id)
    }
}

impl Editor<'_> {
    /// Puts something without room before and after a part of the text.
    pub(crate) fn put_around(
        &mut self,
        range: &Range<Pos>,
        before: &str,
        after: &str,
        moved: &mut Vec<Moved>,
    ) -> Result<()> {
        for (pos, xml) in [(range.end, after), (range.start, before)] {
            let at = Moved::through(moved, pos);
            self.insert_object(at, ObjKind::Beside, xml)?;
            moved.push(Moved::Text { at, old: 0, new: 1 });
        }
        Ok(())
    }

    /// Gives a part of the text a name. If something else has it, that loses it.
    pub fn name_place(&mut self, name: &str, range: &Range<Pos>, moved: &mut Vec<Moved>) -> Result<()> {
        self.forget_place(name, moved)?;
        let (_, id) = Free::new(self.snapshot(), "_").take();
        let (start, end) = marks_of(name, id);
        self.put_around(range, &start, &end, moved)
    }

    /// Takes a bookmark away, and not what it is about. Capitals make no difference.
    pub fn forget_place(&mut self, name: &str, moved: &mut Vec<Moved>) -> Result<()> {
        let mut all = Vec::new();
        self.snapshot().stories.iter().for_each(|s| halves_in(&s.blocks, &mut all));
        let mut gone = Vec::new();
        while let Some(n) =
            all.iter().position(|h| h.name.as_ref().is_some_and(|n| n.to_lowercase() == name.to_lowercase()))
        {
            let start = all.remove(n);
            let end = all[n..].iter().position(|h| h.name.is_none() && h.id == start.id).map(|i| all.remove(n + i));
            gone.extend([Some(start.spot), end.map(|e| e.spot)].into_iter().flatten());
        }
        for spot in gone {
            match spot {
                Spot::Between(id) => self.remove(id)?,
                Spot::In(pos) => {
                    let at = Moved::through(moved, pos);
                    self.take_object(at)?;
                    moved.push(Moved::Text { at, old: 1, new: 0 });
                }
            }
        }
        Ok(())
    }
}
