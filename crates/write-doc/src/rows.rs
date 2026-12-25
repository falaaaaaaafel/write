//! Fields that show a paragraph for each thing that they list, such as tables of contents and lists of sources.
use crate::{
    Editor, Error, Pos, Result, Snapshot,
    boxes::read_para,
    field::{Field, Mark, code_items, mark},
    fresh::Moved,
    model::{Block, NodeId, ObjKind, Para, Props},
    order,
    refs::Refs,
    store::items_of,
    toc::HYPHEN,
    xml::El,
};
use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

/// What such a field shows now, and what it is to show.
pub(crate) struct Rows<'a> {
    pub old: Vec<NodeId>,
    /// Each a paragraph as it stands in a file.
    pub new: Vec<String>,
    /// For each new row the old one that says it already.
    pub kept: &'a [Option<usize>],
    /// The paragraph below which they come. Without it they begin in that of the field.
    pub under: Option<NodeId>,
}

/// The blocks that the rows of a field stand in, if these may be written anew.
pub(crate) fn open_rows<'a>(refs: &Refs, snap: &'a Snapshot, n: usize) -> Option<&'a [Block]> {
    let field = &refs.fields()[n];
    let (head, tail) = (field.range.start.para, field.range.end.para);
    let place = |pos| refs.place(pos);
    let nested = refs.fields().iter().enumerate().any(|(i, f)| {
        i != n && place(f.range.start) < place(field.range.start) && place(field.range.end) <= place(f.range.end)
    });
    // What a tracked change took out stays as it was.
    let struck = snap.para(head).is_some_and(|p| p.struck(field.range.start.at));
    // Such a field names another document that the rows are about too.
    let others = refs.codes.iter().any(|c| c.name == "RD");
    if field.locked || struck || nested || others || field.result.start.para != head || snap.body().para(head).is_none()
    {
        return None;
    }
    around(&snap.body().blocks, head, tail)
}

/// Which rows can stay for which of the new ones: as many as go in the same order. They have to be alike, and
/// `says` tells whether they really say the same. With `first`, the first row holds the beginning of the field, so
/// that it can only be the first of the new ones.
pub(crate) fn keep<K: Eq + Hash>(
    rows: &[K],
    new: &[K],
    first: bool,
    says: impl Fn(usize, usize) -> bool,
) -> Vec<Option<usize>> {
    let mut out = vec![None; new.len()];
    if first && !new.is_empty() && rows[0] == new[0] && says(0, 0) {
        out[0] = Some(0);
    }
    let from = usize::from(first);
    let mut known: HashMap<&K, Vec<usize>> = HashMap::new();
    for (i, k) in rows.iter().enumerate().skip(from) {
        known.entry(k).or_default().push(i);
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (j, k) in new.iter().enumerate().skip(from) {
        let Some(all) = known.get_mut(k) else { continue };
        if let Some(at) = all.iter().position(|i| says(*i, j)) {
            pairs.push((j, all.remove(at)));
        }
    }
    for n in rising(&pairs) {
        out[pairs[n].0] = Some(pairs[n].1);
    }
    out
}

/// What is not written as a letter.
const SIGNS: [char; 3] = ['\t', '\n', HYPHEN];

pub(crate) fn run(props: Vec<El>, content: El) -> El {
    let mut look = El::new("w:rPr");
    props.into_iter().for_each(|p| order::place(&mut look, p, order::RPR));
    El::new("w:r").child(look).child(content)
}

pub(crate) fn text(t: &str) -> El {
    El::new("w:t").with("xml:space", "preserve").text_child(t)
}

/// Adds the runs for some text that looks like something itself. `plain` is what all letters of the row have.
pub(crate) fn line(said: &str, look: &Props, plain: impl Fn() -> Vec<El>, out: &mut Vec<El>) {
    let own: Vec<El> = look.iter().filter_map(|(k, _)| look.el(k)).collect();
    let all = || plain().into_iter().chain(own.clone()).collect();
    for part in said.split_inclusive(SIGNS) {
        let words = part.trim_end_matches(SIGNS);
        if !words.is_empty() {
            out.push(run(all(), text(words)));
        }
        match part.chars().next_back() {
            Some('\t') => out.push(run(vec![El::new("w:noProof")], El::new("w:tab"))),
            Some('\n') => out.push(run(vec![El::new("w:noProof")], El::new("w:br"))),
            Some(HYPHEN) => out.push(run(all(), El::new("w:noBreakHyphen"))),
            _ => {}
        }
    }
}

/// The blocks around both paragraphs, if these stand side by side.
pub(crate) fn around(blocks: &[Block], a: NodeId, b: NodeId) -> Option<&[Block]> {
    let at = |id: NodeId| blocks.iter().position(|k| k.id() == id);
    if let (Some(from), Some(to)) = (at(a), at(b)) {
        return blocks.get(from..=to);
    }
    match blocks.iter().find(|k| k.holds(a))? {
        Block::Group(g) => around(&g.kids, a, b),
        _ => None,
    }
}

/// Whether a section ends between the first and the last of some blocks. Its setup must not go with a row.
pub(crate) fn holds_section(blocks: &[Block]) -> bool {
    let inner = blocks.get(1..blocks.len().saturating_sub(1)).unwrap_or_default();
    inner.iter().any(|b| b.find_para(&mut |p| p.props.has("sectPr").then_some(())).is_some())
}

/// The longest part of some pairs in which both numbers go up, by their places. The first ones go up already.
pub(crate) fn rising(pairs: &[(usize, usize)]) -> Vec<usize> {
    // Where the best part of each length ends, and what comes before each pair in its part.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (Vec::new(), vec![None; pairs.len()]);
    for (n, (_, line)) in pairs.iter().enumerate() {
        let at = ends.partition_point(|e| pairs[*e].1 < *line);
        before[n] = at.checked_sub(1).map(|a| ends[a]);
        match ends.get_mut(at) {
            Some(e) => *e = n,
            None => ends.push(n),
        }
    }
    let mut next = ends.last().copied();
    let mut out = Vec::new();
    while let Some(n) = next {
        out.push(n);
        next = before[n];
    }
    out.reverse();
    out
}

/// How Word shows that there are no rows.
pub(crate) fn warning() -> Props {
    ["b", "bCs", "noProof"].map(|k| (k.to_string(), format!("<w:{k}/>"))).into_iter().collect()
}

impl Editor<'_> {
    /// Writes the rows of a field that are new. `is_row` tells whether a paragraph looks like one.
    pub(crate) fn write_rows(
        &mut self,
        field: &Field<Pos>,
        rows: &Rows,
        is_row: &dyn Fn(&Para) -> bool,
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let Rows { old, new, kept, under } = rows;
        let (begin, mut end) = self.unfold(field, out)?;
        let head = begin.para;
        // What comes after the field is no part of the last row.
        let last = old.last() == Some(&end.para);
        let stays = end.para != head && last && kept.last() == Some(&Some(old.len() - 1));
        if end.para == head || last && !stays {
            let to = self.split(end)?;
            out.push(Moved::Rest { from: end, to });
            end = to;
            // A paragraph with nothing but the mark does not look like a row.
            let rest = self.para(end.para)?;
            if (is_row(&rest) || old.is_empty()) && rest.plain().trim().is_empty() {
                let section = rest.props.get("sectPr").map(|s| ("sectPr".to_string(), s.to_string()));
                self.set_props(end.para, &section.into_iter().collect())?;
            }
        }
        let stay: HashSet<usize> = kept.iter().flatten().copied().collect();
        let gone: Vec<usize> = (0..old.len()).filter(|n| old[*n] != head && !stay.contains(n)).collect();
        for n in &gone {
            self.remove(old[*n])?;
        }
        // The first row is where the field begins, except when that has a paragraph for itself.
        let slot = under.is_none() && old.first().is_none_or(|p| *p == head);
        if under.is_some() {
            let was = self.para(head)?.len();
            self.delete_in(head, begin.at..usize::MAX)?;
            out.push(Moved::Text { at: begin, old: was - self.para(head)?.len(), new: 0 });
        }
        if slot && kept[0].is_none() {
            let row = read_para(&new[0]).ok_or_else(|| Error::Edit("a row of the list is not valid".into()))?;
            let was = self.para(head)?;
            self.delete_in(head, begin.at..usize::MAX)?;
            let left = self.para(head)?.len();
            self.insert_items(begin, &items_of(&row, 0))?;
            self.set_props(head, &row.props.with("sectPr", was.props.get("sectPr")))?;
            out.push(Moved::Text { at: begin, old: was.len() - left, new: row.len() });
        }
        let (mut before, mut waiting) = (under.unwrap_or(head), String::new());
        let mut now = if slot { vec![head] } else { Vec::new() };
        for (n, row) in new.iter().enumerate().skip(usize::from(slot)) {
            match kept[n] {
                Some(k) => {
                    if !waiting.is_empty() {
                        now.extend(self.insert_xml(before, true, &std::mem::take(&mut waiting))?);
                    }
                    before = old[k];
                    now.push(before);
                }
                None => waiting += row,
            }
        }
        if !waiting.is_empty() {
            now.extend(self.insert_xml(before, true, &waiting)?);
        }
        // What was in a row that went is now best looked for in the one that is in its place.
        for n in gone {
            let to = now.get(n).or(now.last()).map_or(begin, |para| Pos { para: *para, at: 0 });
            out.push(Moved::Gone { para: old[n], to });
        }
        debug_assert!(self.para(end.para).is_ok());
        Ok(())
    }

    /// Lets a field say something else in place of its rows, as there are none.
    pub(crate) fn write_no_rows(
        &mut self,
        field: &Field<Pos>,
        rows: &[NodeId],
        text: &str,
        look: &Props,
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let (begin, end) = self.unfold(field, out)?;
        for para in rows.iter().copied().filter(|p| *p != begin.para && *p != end.para) {
            self.remove(para)?;
            out.push(Moved::Gone { para, to: begin });
        }
        if end.para != begin.para {
            self.delete_in(end.para, 0..end.at)?;
            out.push(Moved::Text { at: Pos { at: 0, ..end }, old: end.at, new: 0 });
        }
        let to = if end.para == begin.para { end.at } else { self.para(begin.para)?.len() };
        self.delete_in(begin.para, begin.at..to)?;
        let new = self.insert_text(begin, text, Some(look))?;
        out.push(Moved::Text { at: begin, old: to - begin.at, new: new.at - begin.at });
        Ok(())
    }

    /// Gives a field its marks each on their own, since what it shows can have several paragraphs then. Returns where
    /// that begins and ends.
    fn unfold(&mut self, f: &Field<Pos>, out: &mut Vec<Moved>) -> Result<(Pos, Pos)> {
        let at = Moved::mark(out, f.range.start);
        let close = Moved::mark(out, f.result.end);
        let obj = self.para(at.para)?.run_at(at.at).and_then(|r| r.obj.clone());
        let Some(obj) = obj.filter(|o| matches!(o.mark(), Some(Mark::Simple { .. }))) else {
            let result = Moved::through(out, f.result.start)..close;
            let here = Field { range: at..Moved::through(out, f.range.end), result, ..f.clone() };
            let begin = self.room(&here, out)?;
            // It can have got the mark before its result just now.
            let end = if close.para == begin.para { Pos { at: close.at.max(begin.at), ..begin } } else { close };
            return Ok((begin, end));
        };
        let sign = |kind: &str| mark(kind).to_string();
        let empty = obj.kind != ObjKind::Open;
        if !empty {
            self.take_object(close)?;
            self.insert_object(close, ObjKind::InRun, &sign("end"))?;
        }
        self.take_object(at)?;
        let code = code_items(&f.code, &Props::default());
        let begin = self.insert_object(at, ObjKind::InRun, &sign("begin"))?;
        let begin = self.insert_items(begin, &code)?;
        let begin = self.insert_object(begin, ObjKind::InRun, &sign("separate"))?;
        if empty {
            self.insert_object(begin, ObjKind::InRun, &sign("end"))?;
        }
        let new = begin.at - at.at;
        out.push(Moved::Text { at, old: 1, new: new + usize::from(empty) });
        Ok((begin, if empty { begin } else { Pos { at: close.at + new - 1, ..close } }))
    }
}
