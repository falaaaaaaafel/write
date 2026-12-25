//! Fields that show a paragraph for each thing that they list, such as tables of contents and lists of sources.
use crate::{
    Editor, Error, Pos, Result,
    boxes::read_para,
    field::{Field, Mark, mark},
    fresh::Moved,
    model::{Block, NodeId, ObjKind, Para, Props},
    store::items_of,
    xml::El,
};
use std::collections::HashSet;

/// What such a field shows now, and what it is to show.
pub(crate) struct Rows<'a> {
    pub old: Vec<NodeId>,
    /// Each a paragraph as it stands in a file.
    pub new: Vec<String>,
    /// For each new row the old one that says it already.
    pub kept: &'a [Option<usize>],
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

impl Editor<'_> {
    /// Writes the rows of a field that are new. `is_row` tells whether a paragraph looks like one.
    pub(crate) fn write_rows(
        &mut self,
        field: &Field<Pos>,
        rows: &Rows,
        is_row: &dyn Fn(&Para) -> bool,
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let Rows { old, new, kept } = rows;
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
        let slot = old.first().is_none_or(|p| *p == head);
        if slot && kept[0].is_none() {
            let row = read_para(&new[0]).ok_or_else(|| Error::Edit("a row of the list is not valid".into()))?;
            let was = self.para(head)?;
            self.delete_in(head, begin.at..usize::MAX)?;
            let left = self.para(head)?.len();
            self.insert_items(begin, &items_of(&row, 0))?;
            self.set_props(head, &row.props.with("sectPr", was.props.get("sectPr")))?;
            out.push(Moved::Text { at: begin, old: was.len() - left, new: row.len() });
        }
        let (mut before, mut waiting) = (head, String::new());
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
        let code = El::new("w:instrText").with("xml:space", "preserve").text_child(&f.code).to_string();
        let empty = obj.kind != ObjKind::Open;
        if !empty {
            self.take_object(close)?;
            self.insert_object(close, ObjKind::InRun, &sign("end"))?;
        }
        self.take_object(at)?;
        let mut begin = at;
        for xml in [sign("begin"), code, sign("separate")] {
            begin = self.insert_object(begin, ObjKind::InRun, &xml)?;
        }
        if empty {
            self.insert_object(begin, ObjKind::InRun, &sign("end"))?;
        }
        out.push(Moved::Text { at, old: 1, new: 3 + usize::from(empty) });
        Ok((begin, if empty { begin } else { Pos { at: close.at + 2, ..close } }))
    }
}
