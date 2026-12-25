//! Writes down what fields show now, so that the numbers of captions, references and pages in the text are never
//! out of date.
use crate::{
    Editor, Pos, Result, Selection, Snapshot,
    code::Code,
    contents::Table,
    field::{Field, Mark},
    format::{Formats, on},
    indexing::Renewal,
    listing::{is_filled, is_list},
    model::{IdMap, NodeId, OBJECT, Obj, ObjKind, Para, Props},
    refs::{Pages, Refs},
    store::Item,
    toc::{Entry, Plan, signs},
    xml::El,
};
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
};

/// A change that freshening made, for what has to stay where it is in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// So much text of a paragraph went at a place, and so much came there.
    Text { at: Pos, old: usize, new: usize },
    /// What comes after a place in a paragraph is in another one now.
    Rest { from: Pos, to: Pos },
    /// A paragraph went. What was in it is best looked for here.
    Gone { para: NodeId, to: Pos },
}

impl Moved {
    /// Where a place in the text is now.
    pub fn place(&self, pos: Pos) -> Pos {
        match *self {
            Moved::Text { at, old, new } if pos.para == at.para && pos.at > at.at => {
                let at = match pos.at.checked_sub(at.at + old) {
                    Some(past) => at.at + new + past,
                    None => pos.at.min(at.at + new),
                };
                Pos { at, ..pos }
            }
            Moved::Rest { from, to } if pos.para == from.para && pos.at >= from.at => {
                Pos { at: to.at + pos.at - from.at, ..to }
            }
            Moved::Gone { para, to } if pos.para == para => to,
            _ => pos,
        }
    }

    /// Where it is after all of these.
    pub fn through(all: &[Moved], pos: Pos) -> Pos {
        all.iter().fold(pos, |p, m| m.place(p))
    }

    /// Where a mark is after all of these. Unlike a place it goes on when something is put in before it.
    pub(crate) fn mark(all: &[Moved], pos: Pos) -> Pos {
        all.iter().fold(pos, |p, m| match *m {
            Moved::Text { at, old: 0, new } if at == p => Pos { at: p.at + new, ..p },
            _ => m.place(p),
        })
    }

    /// What is put in right before something that is selected does not become part of it.
    pub fn selection(all: &[Moved], s: Selection) -> Selection {
        let end = |p: Pos, other: Pos| {
            let first = p.para == other.para && p.at < other.at;
            if first { Moved::mark(all, p) } else { Moved::through(all, p) }
        };
        Selection { anchor: end(s.anchor, s.head), head: end(s.head, s.anchor) }
    }
}

/// What a field is to show from now on.
struct Fresh {
    field: Field<Pos>,
    text: String,
    /// What each letter of it brings along, where that is told.
    looks: Vec<Props>,
}

/// How many fields a paragraph can have that are kept up to date. No text has so many, and each takes longer the more
/// there are.
const MOST: usize = 500;

/// The fields in the text that show something else than they should.
fn stale(refs: &Refs) -> Vec<Fresh> {
    let fields = refs.fields();
    let by_para = fields.chunk_by(|a, b| a.range.start.para == b.range.start.para);
    let crowded: HashSet<NodeId> = by_para.filter(|f| f.len() > MOST).map(|f| f[0].range.start.para).collect();
    let mut out = Vec::new();
    // Those that others are in, the innermost last.
    let mut around: Vec<usize> = Vec::new();
    for (n, f) in fields.iter().enumerate() {
        let place = |p| refs.place(p);
        around.retain(|o| place(f.range.start) < place(fields[*o].range.end));
        let mine = around.iter().all(|o| {
            let outer = &fields[*o];
            // One in the code of another says what that does, and one in what another shows goes with that.
            !outer.locked && place(f.range.start) >= place(outer.result.start) && refs.text(*o).is_none()
        });
        around.push(n);
        let para = f.result.start.para;
        if !mine || f.locked || para != f.result.end.para || crowded.contains(&para) {
            continue;
        }
        let (Some(text), Some(p)) = (refs.text(n), refs.para(f.result.start.para)) else { continue };
        let shown = p.plain_in(f.result.start.at..f.result.end.at);
        if shown != text && !p.struck(f.result.start.at) && ours(&f.parts(), &shown) {
            let looks = refs.looks(n).filter(|l| l.len() == text.chars().count()).unwrap_or_default();
            out.push(Fresh { field: f.clone(), text, looks });
        }
    }
    out
}

/// Whether the words in what a field shows are those that Write would use. Word tells where something is in the
/// language of its own menus.
fn ours(code: &Code, shown: &str) -> bool {
    let shown = shown.to_lowercase();
    let words = shown.chars().any(char::is_alphabetic);
    !code.has('p') || !words || ["above", "below", "on page"].iter().any(|w| shown.contains(w))
}

impl Snapshot {
    /// The field around a place that shows what Write works out. What one changes there would be undone.
    pub fn kept_at(&self, formats: &Formats, pos: Pos) -> Option<Field<Pos>> {
        let (n, story) = self.stories.iter().enumerate().find(|(_, s)| s.para(pos.para).is_some())?;
        if !story.has_field_at(pos) {
            return None;
        }
        let mut around = story.fields();
        let order: IdMap<usize> = story.paras().iter().enumerate().map(|(n, p)| (p.id, n)).collect();
        let place = |pos: Pos| (order.get(&pos.para).copied(), pos.at);
        around.retain(|f| place(f.range.start) < place(pos) && place(pos) < place(f.range.end));
        if around.is_empty() || around.iter().any(|f| f.locked) {
            return None;
        }
        let refs = Refs::new(self, formats, &|_| None);
        // The last one is around all others.
        around.into_iter().rev().find(|f| self.is_kept(&refs, n, f))
    }

    /// Whether Write works out what a field in one of the stories shows.
    fn is_kept(&self, refs: &Refs, story: usize, f: &Field<Pos>) -> bool {
        let code = f.parts();
        let whole = f.result.start.para == f.result.end.para;
        match code.name.as_str() {
            "TOC" => story == 0 && Plan::read(&code).is_some() && self.table_stays(f).is_none(),
            "INDEX" | "TOA" => story == 0 && self.table_stays(f).is_none(),
            "ADDIN" => self.writes_cites(f),
            "PAGE" | "NUMPAGES" | "SECTION" | "SECTIONPAGES" => true,
            "STYLEREF" if story > 0 => true,
            "PAGEREF" => whole && code.arg().is_some_and(|a| refs.marked(a).is_some()),
            _ => whole && refs.tells(f),
        }
    }

    /// Which of these stretches of paragraphs have something in them that Write works out.
    pub fn kept_between(&self, formats: &Formats, places: &[(Pos, Pos)]) -> Vec<bool> {
        let refs = Refs::new(self, formats, &|_| None);
        let own = |found: &mut dyn Iterator<Item = &Field<Pos>>| {
            let mut found = found.peekable();
            found.peek().is_some() && found.all(|f| !f.locked)
        };
        self.fields_between(places, |n, f| f.locked || self.is_kept(&refs, n, f), own)
    }

    /// Which of these stretches of paragraphs have a part of a list in them, such as a table of contents or one of
    /// sources, whether Write keeps that up to date or not.
    pub fn listed_between(&self, places: &[(Pos, Pos)]) -> Vec<bool> {
        self.fields_between(places, |_, f| is_list(f), |found| found.next().is_some())
    }

    /// Whether a place is in a list, see [`Snapshot::listed_between`].
    pub fn is_listed(&self, pos: Pos) -> bool {
        let story = self.stories.iter().find(|s| s.para(pos.para).is_some());
        story.is_some_and(|s| s.has_field_at(pos)) && self.listed_between(&[(pos, pos)])[0]
    }

    /// Asks about those fields of some kind that are in, or around, each of these stretches of paragraphs.
    fn fields_between(
        &self,
        places: &[(Pos, Pos)],
        which: impl Fn(usize, &Field<Pos>) -> bool,
        ask: impl Fn(&mut dyn Iterator<Item = &Field<Pos>>) -> bool,
    ) -> Vec<bool> {
        let mut order: IdMap<(usize, usize)> = IdMap::default();
        let mut fields = Vec::new();
        for (n, story) in self.stories.iter().enumerate() {
            order.extend(story.paras().iter().enumerate().map(|(i, p)| (p.id, (n, i))));
            fields.extend(story.fields().into_iter().filter(|f| which(n, f)));
        }
        let place = |pos: Pos| (order.get(&pos.para).copied(), pos.at);
        let ask = |(a, z): &(Pos, Pos)| {
            ask(&mut fields.iter().filter(|f| place(f.range.start) < place(*z) && place(*a) < place(f.range.end)))
        };
        places.iter().map(ask).collect()
    }
}

/// What says in the settings of a document that all its fields are to be brought up to date when it is opened.
const UPDATE: &str = "updateFields";

/// The same in the first mark of one field.
const DIRTY: &str = "w:dirty";

/// Whether Write works out what a field in the text shows.
fn is_ours(f: &Field<Pos>) -> bool {
    is_filled(&f.name()) || matches!(f.name().as_str(), "SEQ" | "STYLEREF" | "REF" | "PAGEREF" | "NOTEREF")
}

/// Whether what it shows depends on nothing that could be out of date in a file.
fn is_live(f: &Field<Pos>) -> bool {
    matches!(f.name().as_str(), "PAGE" | "NUMPAGES" | "SECTION" | "SECTIONPAGES" | "HYPERLINK")
}

fn is_dirty(begin: &Obj) -> bool {
    begin.el().is_some_and(|e| matches!(e.attr(DIRTY), Some("1" | "true" | "on")))
}

/// The first mark of a field that asks for an update, or does not any more. All else in it stays as it is.
fn with_dirty(begin: &Obj, dirty: bool) -> Option<String> {
    let open = |e: &El| {
        let mut out = String::new();
        e.write_open(&mut out);
        out.pop();
        out
    };
    let mut e = begin.el()?;
    let was = open(&e);
    if dirty {
        e.set(DIRTY, "true")
    } else {
        e.unset(DIRTY)
    }
    begin.xml.strip_prefix(&was).map(|rest| open(&e) + rest)
}

impl Snapshot {
    /// The first mark of a field.
    fn begin_of(&self, f: &Field<Pos>) -> Option<&Obj> {
        self.para(f.range.start.para)?.run_at(f.range.start.at)?.obj.as_ref()
    }

    /// Whether the document asks to be brought up to date when it is opened, and has something for that. Programs
    /// that can't work out what fields show leave it to others in this way.
    pub fn asks_for_update(&self) -> bool {
        let all = on(self.settings.get(UPDATE).as_ref()) == Some(true);
        let asks = |f: &Field<Pos>| all || self.begin_of(f).is_some_and(is_dirty);
        self.body().fields().iter().any(|f| is_ours(f) && !f.locked && asks(f))
    }
}

impl Editor<'_> {
    /// Takes note that the document is brought up to date now. For fields that others have to do it is still asked.
    pub fn answer_update(&mut self) -> Result<()> {
        let snap = self.snapshot().clone();
        let all = on(snap.settings.get(UPDATE).as_ref()) == Some(true);
        for f in snap.body().fields() {
            let Some(begin) = snap.begin_of(&f) else { continue };
            let dirty = is_dirty(begin);
            let left = !is_ours(&f) && !is_live(&f) && (all || dirty);
            if left != dirty
                && let Some(xml) = with_dirty(begin, left)
            {
                self.replace_object(f.range.start, &xml)?;
            }
        }
        if all { self.define("settings", UPDATE, None) } else { Ok(()) }
    }
}

/// Paragraphs in boxes that are to change, by their places in the text.
#[derive(Default)]
pub(crate) struct Boxed(BTreeMap<usize, Para>);

impl Boxed {
    fn change(&mut self, refs: &Refs, pos: Pos, f: impl FnOnce(Para) -> Para) {
        let place = refs.place(pos).0;
        if let Some(p) = self.0.remove(&place).or_else(|| refs.para(pos.para).map(|p| (**p).clone())) {
            self.0.insert(place, f(p));
        }
    }

    /// Changes what a field shows. One that shows nothing yet stays like that.
    fn show(&mut self, refs: &Refs, f: &Fresh) {
        let result = f.field.result.start.at..f.field.result.end.at;
        self.change(refs, f.field.range.start, |p| {
            if p.seen_in(result.clone()).is_empty() {
                return p;
            }
            p.with_letters(result, |look| f.text.chars().map(|c| Item::letter(c, look)).collect())
        });
    }

    /// Puts something before and after a part of the text, if that is in a box.
    pub fn wrap(&mut self, refs: &Refs, range: &Range<Pos>, before: &str, after: &str) -> bool {
        if refs.host(refs.place(range.start).0).is_none() {
            return false;
        }
        let was = refs.para(range.start.para).map_or(0, |p| p.len());
        self.change(refs, range.start, |p| {
            let obj = |xml: &str| Obj { kind: ObjKind::Beside, xml: xml.into() };
            let item = |xml: &str| Item { ch: OBJECT, props: Props::default(), obj: Some(obj(xml)) };
            let end = if range.end.at == was { p.len() } else { range.end.at.min(p.len()) };
            p.spliced(end..end, [item(after)]).spliced(range.start.at..range.start.at, [item(before)])
        });
        true
    }
}

impl Editor<'_> {
    /// Brings what the fields of the document show up to date. `pages` tells the page of a place as the document
    /// was laid out before. Formats are those of the document. The lines of the table of contents around `anew` are
    /// all written anew, also those that say the right thing.
    pub fn freshen(&mut self, formats: &Formats, pages: Pages, anew: Option<Pos>) -> Result<Vec<Moved>> {
        let snap = self.snapshot().clone();
        if !snap.stories.iter().any(|s| s.paras().iter().any(|p| p.has_fields())) {
            return Ok(Vec::new());
        }
        let refs = Refs::new(&snap, formats, pages);
        let whole = |f: &Field<Pos>| {
            let around = |at| (refs.place(f.range.start)..=refs.place(f.range.end)).contains(&refs.place(at));
            anew.is_some_and(around)
        };
        let stale_table = |(n, f)| Table::stale(&refs, &snap, n, whole(f));
        let mut tables: Vec<Table> = refs.fields().iter().enumerate().filter_map(stale_table).collect();
        let was = || self.before_last();
        let due = |(n, f)| Renewal::of(&refs, &snap, n, whole(f), &was);
        let mut renewals: Vec<Renewal> = refs.fields().iter().enumerate().filter_map(due).collect();
        // One that shares a paragraph with the one before it has to wait until that is written.
        let mut taken: HashSet<NodeId> = HashSet::new();
        let mut is_apart = |ends: [NodeId; 2]| {
            let apart = ends.iter().all(|p| !taken.contains(p));
            taken.extend(ends.into_iter().filter(|_| apart));
            apart
        };
        tables.retain(|t| is_apart(t.ends()));
        renewals.retain(|r| is_apart(r.ends()));
        let anew: HashSet<NodeId> = tables.iter().flat_map(Table::loses).collect();
        let (mut out, mut boxes) = (Vec::new(), Boxed::default());
        // From the end on, so that the places of those before stay the same.
        for f in stale(&refs).iter().rev().filter(|f| !anew.contains(&f.field.range.start.para)) {
            match refs.host(refs.place(f.field.range.start).0) {
                Some(_) => boxes.show(&refs, f),
                None => self.show(f, &mut out)?,
            }
        }
        let names = self.name_places(&refs, &tables, &mut boxes, &mut out)?;
        for (t, names) in tables.iter().zip(names) {
            let page = |e: &Entry| refs.page_of(e.about.start).unwrap_or_else(|| "1".into());
            let pages: Vec<String> = t.entries.iter().map(page).collect();
            self.write_table(formats, t, &names, &pages, &mut out)?;
        }
        for r in &renewals {
            self.renew(formats, r, &mut out)?;
        }
        self.keep_boxes(&refs, boxes, &out)?;
        Ok(out)
    }

    /// Writes what is new in boxes.
    fn keep_boxes(&mut self, refs: &Refs, boxes: Boxed, moved: &[Moved]) -> Result<()> {
        let mut by_object: Vec<(Pos, Vec<(usize, Para)>)> = Vec::new();
        for (place, para) in boxes.0 {
            let Some(host) = refs.host(place) else { continue };
            match by_object.last_mut().filter(|o| o.0 == host.at) {
                Some(o) => o.1.push((host.nth, para)),
                None => by_object.push((host.at, vec![(host.nth, para)])),
            }
        }
        for (pos, paras) in by_object {
            let pos = Moved::through(moved, pos);
            let obj = self.para(pos.para)?.run_at(pos.at).and_then(|r| r.obj.clone());
            if let Some(xml) = obj.and_then(|o| o.with_boxed(&paras)) {
                self.replace_object(pos, &xml)?;
            }
        }
        Ok(())
    }

    /// Changes no more of what a field shows than differs, so that what the user did to the rest stays.
    fn show(&mut self, f: &Fresh, out: &mut Vec<Moved>) -> Result<()> {
        let Fresh { field, text, looks } = f;
        let p = self.para(field.range.start.para).ok().filter(|_| field.range.start.para == field.result.start.para);
        // An empty field shows its text as its own mark looks.
        let own = p.and_then(|p| p.run_at(field.range.start.at).map(|r| r.props.clone()));
        let result = self.room(field, out)?;
        let p = self.para(result.para)?;
        let seen: Vec<(usize, char)> = p.seen_in(result.at..result.at + (field.result.end.at - field.result.start.at));
        let new: Vec<char> = text.chars().collect();
        let head = seen.iter().zip(&new).take_while(|(a, b)| a.1 == **b).count();
        let rest = seen[head..].iter().rev().zip(new[head..].iter().rev());
        let tail = rest.take_while(|(a, b)| a.1 == **b).count();
        let gone = &seen[head..seen.len() - tail];
        let come = &new[head..new.len() - tail];
        let at = match (gone.first(), seen[..head].last()) {
            (Some(first), _) => first.0,
            (None, Some(last)) => last.0 + 1,
            (None, None) => seen.first().map_or(result.at, |s| s.0),
        };
        // It looks like what it replaces, or else like the letter beside it.
        let like = gone.first().or(seen[..head].last()).or(seen.first());
        let props: Option<Props> = like.and_then(|l| p.run_at(l.0)).map(|r| r.props.clone()).or(own);
        let mut props = props;
        if let Some(props) = props.as_mut().filter(|_| !looks.is_empty()) {
            // What only some of the letters there have came with these from what they are about.
            let all = |k: &str| seen.iter().filter_map(|(at, _)| p.run_at(*at)).all(|r| r.props.has(k));
            *props = signs().filter(|k| !all(k)).fold(props.clone(), |p, k| p.with(k, None));
        }
        for (at, _) in gone.iter().rev() {
            self.take_object(Pos { at: *at, ..result })?;
            out.push(Moved::Text { at: Pos { at: *at, ..result }, old: 1, new: 0 });
        }
        let from = Pos { at, ..result };
        let mut to = from;
        // The letters in parts that bring the same along.
        let brings = |n: usize| looks.get(head + n).filter(|l| !l.is_empty());
        let mut at = 0;
        while at < come.len() {
            let end = (at..come.len()).find(|n| brings(*n) != brings(at)).unwrap_or(come.len());
            let look = brings(at)
                .map(|l| l.iter().fold(props.clone().unwrap_or_default(), |look, (k, v)| look.with(k, Some(v))));
            let part: String = come[at..end].iter().collect();
            to = self.insert_text(to, &part, look.as_ref().or(props.as_ref()))?;
            at = end;
        }
        out.push(Moved::Text { at: from, old: 0, new: to.at - from.at });
        // A link that all words have gone from goes too.
        let end = gone.last().map_or(to.at, |l| l.0 + 1 + come.len() - gone.len());
        while let Some(at) = self.prune_one(result.para, from.at..end)? {
            out.push(Moved::Text { at: Pos { at, ..result }, old: 2, new: 0 });
        }
        Ok(())
    }

    /// Gives a field a place for what it shows, if it has none, and returns that.
    pub(crate) fn room(&mut self, field: &Field<Pos>, out: &mut Vec<Moved>) -> Result<Pos> {
        let at = field.result.start;
        let p = self.para(at.para)?;
        let mark = |at: usize| p.run_at(at).and_then(|r| r.obj.clone());
        let before = at.at.checked_sub(1).and_then(mark);
        let simple = (field.range.start == at).then(|| mark(at.at)).flatten();
        if let Some(o) = simple.filter(|o| matches!(o.mark(), Some(Mark::Simple { .. }))) {
            let begin = o.xml.trim_end().trim_end_matches("</w:fldSimple>").trim_end();
            let begin = begin.trim_end_matches('>').trim_end_matches('/').trim_end();
            self.take_object(at)?;
            let inside = self.insert_object(at, ObjKind::Open, &format!("{begin}>"))?;
            self.insert_object(inside, ObjKind::Close, "</w:fldSimple>")?;
            out.push(Moved::Text { at, old: 1, new: 2 });
            return Ok(inside);
        }
        if matches!(before.and_then(|o| o.mark()), Some(Mark::Result) | Some(Mark::Simple { .. }))
            || field.result.start != field.result.end
        {
            return Ok(at);
        }
        let inside = self.insert_object(at, ObjKind::InRun, "<w:fldChar w:fldCharType=\"separate\"/>")?;
        out.push(Moved::Text { at, old: 0, new: 1 });
        Ok(inside)
    }
}
