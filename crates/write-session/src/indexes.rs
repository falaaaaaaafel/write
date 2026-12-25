//! Marking what goes into indexes and tables of authorities, and making those.
use crate::{
    Error, Query, Session,
    session::{guarded, read_file, session_name},
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use write_doc::{
    Authorities, Document, Entry, Index, Moved, Pos,
    authorities::{AuthorityMark, AuthorityPlan},
    field::Field,
    format::rows_of,
    index::{IndexLine, IndexMark, IndexPlan},
    model::{Block, Group, GroupKind, NodeId},
    refs::Refs,
    rich::Rich,
};
use write_layout::Area;

/// The most letters that a term has. Longer text was not selected to be one.
const LONGEST: usize = 500;

/// What the tables of a document list in two columns: words to look for, and the entry for them.
fn words_in(blocks: &[Block], out: &mut Vec<(String, Entry)>) {
    let said = |cell: &Group| -> String {
        let paras: Vec<String> = cell.paras().iter().map(|p| p.plain()).collect();
        paras.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    };
    for b in blocks {
        let Block::Group(g) = b else { continue };
        if g.kind != GroupKind::Table {
            words_in(&g.kids, out);
            continue;
        }
        for (_, cells) in rows_of(g) {
            let mut cells = cells.iter().map(|c| said(c));
            let (Some(find), entry) = (cells.next().filter(|f| !f.is_empty()), cells.next()) else { continue };
            // Without an entry the words are one themselves.
            let mark = match entry.filter(|e| !e.is_empty()) {
                Some(e) => IndexMark::parted(&Rich::plain(&e)),
                None => Some(IndexMark::of(Rich::plain(&find))),
            };
            out.extend(mark.map(|m| (find, Entry::Index(m))));
        }
    }
}

/// Lets the first of some marks say what an authority is, as another one no longer does.
fn hand_on(from: &Entry, others: &[AuthorityMark]) -> Vec<Option<Entry>> {
    let Entry::Authority(AuthorityMark { long, category, .. }) = from else { return vec![] };
    let first = others.first().map(|m| AuthorityMark { long: long.clone(), category: *category, ..m.clone() });
    first.map(|m| Some(Entry::Authority(m))).into_iter().collect()
}

impl Session {
    /// The selected text as a term for a mark, with the look that it has by itself.
    pub fn selected_term(&self) -> Option<Rich> {
        let (from, to) = self.snapshot().ordered(self.selection).filter(|(a, z)| a.para == z.para && a.at < z.at)?;
        let out = self.snapshot().term(&self.layout().formats, from.para, from.at..to.at);
        (!out.is_empty() && out.letters().count() <= LONGEST).then_some(out)
    }

    /// Where a mark for what is selected goes: right after it.
    fn mark_at(&self) -> Pos {
        self.snapshot().ordered(self.selection).map_or(self.selection.head, |o| o.1)
    }

    fn place_to_mark(&self) -> Result<Pos, Error> {
        let at = self.mark_at();
        match self.layout().area_of(at.para) {
            Some(Area::Body | Area::Note) => {}
            _ => return Err(Error::NoMark),
        }
        if self.snapshot().is_listed(at) {
            return Err(Error::MarkInList);
        }
        self.check_told(&[at]).map(|()| at)
    }

    /// Whether something can be marked where the caret is.
    pub fn can_mark(&self) -> bool {
        self.place_to_mark().is_ok()
    }

    /// Marks the selected text, or the place of the caret.
    pub fn mark_entry(&mut self, e: &Entry) -> Result<(), Error> {
        let at = self.place_to_mark()?;
        self.put_marks(vec![(at, e.clone())]).map(drop)
    }

    /// Marks these words wherever they stand just so: for an index the first time in each paragraph, and for a table
    /// of authorities each time, by its short name too. Returns how many marks there are more.
    pub fn mark_all(&mut self, e: &Entry, words: &str) -> Result<usize, Error> {
        let places = match e {
            Entry::Index(_) => self.first_places(&[(words.into(), e.clone())]),
            Entry::Authority(a) => self.places_of(a, words),
        };
        self.put_marks(places)
    }

    /// Marks for the index what the tables of another document list: words to look for, and beside them their entries.
    pub fn mark_from(&mut self, path: &Path) -> Result<usize, Error> {
        let bytes = read_file(path)?;
        let name = session_name(path);
        let words = guarded(&name.clone(), || {
            let list = Document::open(&bytes).map_err(|e| Error::Damaged(name, e))?;
            let mut words = Vec::new();
            words_in(&list.snapshot().body().blocks, &mut words);
            Ok(words)
        })?;
        if words.is_empty() {
            return Err(Error::NoWords);
        }
        self.put_marks(self.first_places(&words))
    }

    /// Where words stand that are not part of longer ones, nor of something that Write makes. They come in the order
    /// that they end in, each with the place of its words among all of them.
    fn whole_words(&self, words: &[&str]) -> Vec<((Pos, Pos), usize)> {
        let found = |words: &str| self.find_now(&Query { text: words.trim().into(), case: true, whole: true });
        let (hits, of): (Vec<_>, Vec<_>) =
            words.iter().enumerate().flat_map(|(n, w)| found(w).into_iter().map(move |hit| (hit, n))).unzip();
        let kept = self.snapshot().kept_between(&self.layout().formats, &hits);
        let listed = self.snapshot().listed_between(&hits);
        let stays = kept.into_iter().zip(listed).map(|(kept, listed)| !kept && !listed);
        let mut all: Vec<_> = hits.into_iter().zip(of).zip(stays).filter(|h| h.1).map(|h| h.0).collect();
        let paras = self.snapshot().stories.iter().flat_map(|s| s.paras());
        let order: HashMap<NodeId, usize> = paras.enumerate().map(|(n, p)| (p.id, n)).collect();
        all.sort_by_key(|((from, to), n)| (order.get(&from.para).copied(), to.at, from.at, *n));
        all
    }

    /// Where these words first stand in each paragraph that does not have the mark for them yet.
    fn first_places(&self, words: &[(String, Entry)]) -> Vec<(Pos, Entry)> {
        let known = self.snapshot().entries(&self.layout().formats);
        let mut done: HashSet<(NodeId, String)> =
            known.iter().map(|(f, e)| (f.range.start.para, e.code().text())).collect();
        let codes: Vec<String> = words.iter().map(|w| w.1.code().text()).collect();
        let hits = self.whole_words(&words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>()).into_iter();
        let first = hits.filter(|((_, at), n)| done.insert((at.para, codes[*n].clone())));
        first.map(|((_, at), n)| (at, words[n].1.clone())).collect()
    }

    fn places_of(&self, a: &AuthorityMark, words: &str) -> Vec<(Pos, Entry)> {
        let mut hits = self.whole_words(&[words, &a.short]);
        // The short name can be a part of the long one.
        let long: Vec<(Pos, Pos)> = hits.iter().filter(|h| h.1 == 0).map(|h| h.0).collect();
        let over = |(a, z): (Pos, Pos)| long.iter().any(|h| h.0.para == a.para && h.0.at < z.at && a.at < h.1.at);
        hits.retain(|(hit, n)| *n == 0 || !over(*hit));
        let known: Vec<(Field<Pos>, AuthorityMark)> = self
            .snapshot()
            .entries(&self.layout().formats)
            .into_iter()
            .filter_map(|(f, e)| if let Entry::Authority(m) = e { Some((f, m)) } else { None })
            .filter(|(_, m)| m.key() == a.key())
            .collect();
        let has_mark = |at: Pos| known.iter().any(|(f, _)| self.nothing_between(at, f.range.start));
        // Only one of them has to say what it is.
        let mut told = known.iter().any(|(_, m)| m.long.is_some());
        let mut out = Vec::new();
        for at in hits.into_iter().map(|((_, at), _)| at).filter(|at| !has_mark(*at)) {
            let mark = match std::mem::replace(&mut told, true) {
                true => AuthorityMark { long: None, category: None, ..a.clone() },
                false => a.clone(),
            };
            out.push((at, Entry::Authority(mark)));
        }
        out
    }

    /// Whether nothing shows between two places of a paragraph.
    fn nothing_between(&self, a: Pos, z: Pos) -> bool {
        let p = self.snapshot().para(a.para).filter(|_| a.para == z.para);
        p.is_some_and(|p| p.plain_in(a.at.min(z.at)..a.at.max(z.at)).is_empty())
    }

    /// Puts marks at places that come in the order of the text.
    fn put_marks(&mut self, places: Vec<(Pos, Entry)>) -> Result<usize, Error> {
        if places.is_empty() {
            return Ok(0);
        }
        self.around_text(|e, _, moved| {
            // From the back, so that the places before stay where they are.
            for (at, entry) in places.iter().rev() {
                let end = e.put_mark(*at, &entry.code())?;
                moved.push(Moved::Text { at: *at, old: 0, new: end.at - at.at });
            }
            Ok(None)
        })?;
        Ok(places.len())
    }

    /// The marks beside the caret or in what is selected, and where they are.
    pub fn entries_here(&self) -> Vec<(Pos, Entry)> {
        let Some((from, to)) = self.snapshot().ordered(self.selection) else { return vec![] };
        let near = |f: &Field<Pos>| {
            let r = &f.range;
            self.nothing_between(r.end, from)
                || self.nothing_between(to, r.start)
                || r.start.para == from.para && from.para == to.para && from.at < r.start.at && r.end.at < to.at
        };
        let all = self.snapshot().entries(&self.layout().formats).into_iter();
        all.filter(|(f, _)| near(f)).map(|(f, e)| (f.range.start, e)).collect()
    }

    /// What the tables of authorities can have, each once and as it was said first.
    pub fn marked_authorities(&self) -> Vec<AuthorityMark> {
        let mut known = HashSet::new();
        let all = self.snapshot().entries(&self.layout().formats).into_iter();
        let marks = all.filter_map(|(_, e)| if let Entry::Authority(m) = e { Some(m) } else { None });
        marks.filter(|m| m.long.is_some() && known.insert(m.key())).collect()
    }

    /// Lets the mark at a place say something else. Others for the same authority go along with its short name, if they
    /// need this one to say what that is.
    pub fn change_entry(&mut self, at: Pos, to: &Entry) -> Result<(), Error> {
        self.rewrite_marks(at, |here, others| {
            let named = match to {
                Entry::Authority(m) if m.long.is_some() => m.short.clone(),
                _ => return [vec![Some(to.clone())], hand_on(here, others)].concat(),
            };
            let others = others.iter().map(|m| Entry::Authority(AuthorityMark { short: named.clone(), ..m.clone() }));
            [Some(to.clone())].into_iter().chain(others.map(Some)).collect()
        })
    }

    /// Takes the mark at a place away. If only this one says what an authority is, the next one does so then, as when
    /// its text goes.
    pub fn remove_entry(&mut self, at: Pos) -> Result<(), Error> {
        self.rewrite_marks(at, |_, _| vec![None])
    }

    /// Writes the mark at a place anew, or takes it away. `change` gets what it says, with the other marks for the same
    /// authority if these need it, and returns what they all say then.
    fn rewrite_marks(
        &mut self,
        at: Pos,
        change: impl FnOnce(&Entry, &[AuthorityMark]) -> Vec<Option<Entry>>,
    ) -> Result<(), Error> {
        let all = self.snapshot().entries(&self.layout().formats);
        let Some(here) = all.iter().position(|(f, _)| f.range.start == at) else { return Ok(()) };
        let name = |e: &Entry| if let Entry::Authority(m) = e { Some(m.key()) } else { None };
        let tells = |n: usize| matches!(&all[n].1, Entry::Authority(m) if m.long.is_some());
        let mut same: Vec<usize> =
            (0..all.len()).filter(|n| *n != here && name(&all[*n].1) == name(&all[here].1)).collect();
        if !tells(here) || same.iter().any(|n| tells(*n)) {
            same.clear();
        }
        let others =
            same.iter().filter_map(|n| if let Entry::Authority(m) = &all[*n].1 { Some(m.clone()) } else { None });
        let now = change(&all[here].1, &others.collect::<Vec<_>>());
        let mut changes: Vec<(usize, Option<Entry>)> = [here].into_iter().chain(same).zip(now).collect();
        changes.sort_by_key(|c| c.0);
        self.around_text(|e, _, moved| {
            // From the back, so that the places before stay where they are.
            for (n, to) in changes.iter().rev() {
                let (f, at) = (&all[*n].0, all[*n].0.range.start);
                let end = match to {
                    Some(to) => e.change_mark(f, &to.code())?,
                    None => e.take_mark(f).map(|()| at)?,
                };
                moved.push(Moved::Text { at, old: f.range.end.at - at.at, new: end.at - at.at });
            }
            Ok(None)
        })
    }

    // --- Indexes and tables ---------------------------------------------------------------------

    /// The index that the caret is in, as it was asked for.
    pub fn index(&self) -> Option<Index> {
        let snap = self.snapshot();
        snap.index_of(&self.layout().formats, &snap.index_at(self.selection.head)?)
    }

    /// The table of authorities that the caret is in, as it was asked for.
    pub fn authorities(&self) -> Option<Authorities> {
        let snap = self.snapshot();
        snap.authorities_of(&self.layout().formats, &snap.authorities_at(self.selection.head)?)
    }

    /// Whether an index where the caret is can have columns of its own.
    pub fn takes_columns(&self) -> bool {
        self.snapshot().takes_columns(self.selection.head)
    }

    /// The first lines that an index would have, up to so many.
    pub fn index_lines(&self, plan: &IndexPlan, most: usize) -> Vec<IndexLine> {
        self.lines(|refs| refs.index(plan), most)
    }

    /// The first lines that a table of authorities would have, up to so many.
    pub fn authority_lines(&self, plan: &AuthorityPlan, most: usize) -> Vec<IndexLine> {
        self.lines(|refs| refs.authorities(plan), most)
    }

    /// The lines that an entry would have in an index by itself, with its mark at a place or else at the caret.
    pub fn entry_lines(&self, m: &IndexMark, at: Option<Pos>) -> Vec<IndexLine> {
        self.lines(|refs| Some(refs.entry(m, at.unwrap_or_else(|| self.mark_at()))), usize::MAX)
    }

    fn lines(&self, of: impl FnOnce(&Refs) -> Option<Vec<IndexLine>>, most: usize) -> Vec<IndexLine> {
        let layout = self.layout();
        let page = |pos| layout.page_at(pos);
        let mut all = of(&Refs::new(self.snapshot(), &layout.formats, &page)).unwrap_or_default();
        all.truncate(most);
        all
    }

    /// The categories of authorities that the text refers to.
    pub fn categories(&self) -> Vec<usize> {
        self.snapshot().categories(&self.layout().formats)
    }

    /// Puts an index between the paragraphs where the caret is.
    pub fn insert_index(&mut self, x: &Index) -> Result<(), Error> {
        self.insert_list(|e, at, moved| e.insert_index(at, x, moved))
    }

    /// Puts tables of authorities between the paragraphs where the caret is.
    pub fn insert_authorities(&mut self, tables: &[Authorities]) -> Result<(), Error> {
        self.insert_list(|e, at, moved| e.insert_authorities(at, tables, moved))
    }

    /// Asks for something else from the index that the caret is in.
    pub fn change_index(&mut self, x: &Index) -> Result<(), Error> {
        self.change_list(|e, f, moved| e.change_index(f, x, moved))
    }

    /// Asks for something else from the table of authorities that the caret is in.
    pub fn change_authorities(&mut self, t: &Authorities) -> Result<(), Error> {
        self.change_list(|e, f, moved| e.change_authorities(f, t, moved).map(|()| f.range.start))
    }
}
