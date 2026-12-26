//! Finding text, and replacing it.
use crate::{Error, Session, look::shows};
use std::{collections::HashMap, sync::Arc};
use write_doc::{Pos, Selection, Snapshot, model::*};
use write_layout::Area;

/// What to look for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// Capital letters count.
    pub case: bool,
    /// Only where it is not a part of a longer word.
    pub whole: bool,
}

/// How many places were replaced, of all that were found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Replaced {
    pub done: usize,
    pub all: usize,
}

/// The places that a query was found at, with what they were found in.
pub(crate) type Hits = (Query, Arc<Snapshot>, Arc<[(Pos, Pos)]>);

/// What counts as the same character: signs that keyboards do not have go by those that they have.
fn plain(c: char, case: bool) -> char {
    match c {
        '‘' | '’' | '‚' | '‛' => '\'',
        '“' | '”' | '„' | '‟' => '"',
        '\u{A0}' | '\u{202F}' | '\u{2007}' => ' ',
        '\u{2011}' => '-',
        _ if case || c.is_ascii() => {
            if case {
                c
            } else {
                c.to_ascii_lowercase()
            }
        }
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// A replacement in the letters that were found: as a name, all in capitals, or as it is.
pub(crate) fn in_kind(found: &str, with: &str) -> String {
    let letters: Vec<char> = found.chars().filter(|c| c.is_alphabetic()).collect();
    if with.chars().any(char::is_uppercase) || !letters.first().is_some_and(|c| c.is_uppercase()) {
        return with.into();
    }
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return with.to_uppercase();
    }
    let mut rest = with.chars();
    rest.next().map_or(String::new(), |c| c.to_uppercase().chain(rest).collect())
}

impl Session {
    /// Every place in the text and the notes that has this, in order.
    pub fn find(&self, q: &Query) -> Arc<[(Pos, Pos)]> {
        if let Some((query, snapshot, hits)) = &*self.hits.borrow()
            && query == q
            && Arc::ptr_eq(snapshot, self.snapshot())
        {
            return hits.clone();
        }
        let hits: Arc<[(Pos, Pos)]> = self.find_now(q).into();
        *self.hits.borrow_mut() = Some((q.clone(), self.snapshot().clone(), hits.clone()));
        hits
    }

    pub(crate) fn find_now(&self, q: &Query) -> Vec<(Pos, Pos)> {
        let want: Vec<char> = q.text.chars().map(|c| plain(c, q.case)).collect();
        let mut out = Vec::new();
        let Some(first) = want.first() else { return out };
        let part_of_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
        // What a paragraph says without what does not show, and where each character of it is.
        let (mut text, mut places): (Vec<char>, Vec<usize>) = (Vec::new(), Vec::new());
        for p in self.snapshot().stories.iter().flat_map(|s| s.paras()) {
            if p.text.len() < want.len() {
                continue;
            }
            text.clear();
            places.clear();
            for (i, c) in p.text.chars().enumerate().filter(|(_, c)| *c != OBJECT) {
                text.push(plain(c, q.case));
                places.push(i);
            }
            let mut found = Vec::new();
            let mut at = 0;
            while at + want.len() <= text.len() {
                let end = at + want.len();
                let alone = || !part_of_word(at.checked_sub(1).map(|i| &text[i])) && !part_of_word(text.get(end));
                if text[at] == *first && text[at..end] == want[..] && (!q.whole || alone()) {
                    found.push(places[at]..places[end - 1] + 1);
                    at = end;
                } else {
                    at += 1;
                }
            }
            if found.is_empty() || !matches!(self.layout().area_of(p.id), Some(Area::Body | Area::Note)) {
                continue;
            }
            // Hidden text is there but cannot be seen or selected.
            let seen = |r: &std::ops::Range<usize>| {
                let covers = |at: usize| self.shows_at(p.id, at);
                covers(r.start) && covers(r.end - 1)
            };
            let pos = |at| Pos { para: p.id, at };
            out.extend(found.into_iter().filter(seen).map(|r| (pos(r.start), pos(r.end))));
        }
        out
    }

    /// Whether the character at this place shows.
    fn shows_at(&self, id: NodeId, at: usize) -> bool {
        let Some(b) = self.layout().shown(id) else { return false };
        let letters = &b.shaped.clusters[b.shaped.label..];
        let i = letters.partition_point(|c| c.at as usize <= at);
        i.checked_sub(1).is_some_and(|i| at < letters[i].at as usize + usize::from(letters[i].len))
    }

    /// Which of the places is selected, counted from the first.
    pub fn found_here(&self, hits: &[(Pos, Pos)]) -> Option<usize> {
        let here = self.snapshot().ordered(self.selection)?;
        hits.iter().position(|h| *h == here)
    }

    /// Selects the next place that has this, or the one before. After the last comes the first.
    pub fn find_next(&mut self, q: &Query, back: bool) -> bool {
        let hits = self.find(q);
        let Some(n) = self.among(&hits, back) else { return false };
        self.doc.break_typing();
        self.stand(hits[n].0, hits[n].1, false);
        true
    }

    /// Which of these places comes next, or before what is selected. After the last comes the first.
    pub(crate) fn among(&self, places: &[(Pos, Pos)], back: bool) -> Option<usize> {
        let (from, to) = self.snapshot().ordered(self.selection).unwrap_or((self.selection.head, self.selection.head));
        // A place counts as next when it does not begin before the caret.
        let snap = self.snapshot();
        let before = |a: Pos, b: Pos| a != b && snap.ordered(Selection { anchor: a, head: b }) == Some((a, b));
        if back {
            return places.iter().rposition(|h| before(h.0, from)).or(places.len().checked_sub(1));
        }
        let start = if self.any_selected() && places.contains(&(from, to)) { to } else { from };
        places.iter().position(|h| !before(h.0, start)).or((!places.is_empty()).then_some(0))
    }

    /// Replaces what is selected when it is one of the places, and goes to the next.
    pub fn replace(&mut self, q: &Query, with: &str) -> Result<(), Error> {
        let hits = self.find(q);
        let here = self.found_here(&hits).map(|i| hits[i]);
        let told = here.is_some_and(|h| self.kept_among(&[h])[0]);
        if let Some(h) = here.filter(|_| !told) {
            self.replace_hits(q, &[h], with, true)?;
        }
        self.find_next(q, false);
        if told { Err(Error::Told) } else { Ok(()) }
    }

    /// Replaces every place in one step, except where Write writes what is there itself.
    pub fn replace_all(&mut self, q: &Query, with: &str) -> Result<Replaced, Error> {
        let mut hits = self.find(q).to_vec();
        let all = hits.len();
        let mut kept = self.kept_among(&hits).into_iter();
        hits.retain(|_| kept.next() == Some(false));
        if hits.is_empty() && all > 0 {
            return Err(Error::Told);
        }
        self.replace_hits(q, &hits, with, false)?;
        Ok(Replaced { done: hits.len(), all })
    }

    fn kept_among(&self, hits: &[(Pos, Pos)]) -> Vec<bool> {
        self.snapshot().kept_between(&self.layout().formats, hits)
    }

    fn replace_hits(&mut self, q: &Query, hits: &[(Pos, Pos)], with: &str, follow: bool) -> Result<(), Error> {
        let snap = self.snapshot().clone();
        self.replace_places(hits, follow, |n| {
            let (a, z) = hits[n];
            let found = || snap.para(a.para).map_or(String::new(), |p| p.plain_in(a.at..z.at));
            if q.case { with.to_string() } else { in_kind(&found(), with) }
        })
    }

    /// Puts other text in some places, each time in the letters that were there. The caret goes along to the first
    /// of them, or stays where it is.
    pub(crate) fn replace_places(
        &mut self,
        hits: &[(Pos, Pos)],
        follow: bool,
        with: impl Fn(usize) -> String,
    ) -> Result<(), Error> {
        if hits.is_empty() {
            return Ok(());
        }
        self.end_composing();
        self.settle_typing();
        let (snap, before) = (self.snapshot().clone(), self.selection);
        let pens: HashMap<_, _> = hits.iter().map(|(a, _)| (a.para, self.pen_at(a.para))).collect();
        let after = self.doc.edit(Some(before), |e| {
            let mut end = before.head;
            // From the back, so that the places before stay where they are.
            for (n, (a, z)) in hits.iter().enumerate().rev() {
                let Some(p) = snap.para(a.para) else { continue };
                let letters = p.spans().find(|(at, r)| at + r.len > a.at && shows(r)).map(|(_, r)| r.props.clone());
                let new = with(n);
                end = e.write(*a, z.at, &new, letters.as_ref(), pens[&a.para].setting())?;
            }
            Ok(Some(Selection::caret(if follow { end } else { before.head })))
        });
        self.show(after.map_err(Error::Edit)?);
        // The caret may have been inside of something that is shorter now.
        let head = self.selection.head;
        let len = self.snapshot().para(head.para).map_or(0, |p| p.len());
        let at = self.snap(Pos { at: head.at.min(len), ..head });
        self.stand(at, at, false);
        Ok(())
    }
}
