//! Writes citations and lists of sources as the style of the document says.
use crate::{
    Document, Editor, Error, NoteRef, Pos, Result, Snapshot, StyleDraft,
    cites::{CiteStyle, Cited, InText, cite_boxes, json_in, of_zotero},
    field::{Field, field_items},
    format::Formats,
    fresh::Moved,
    model::{Block, IdMap, NodeId, Para, Props},
    refs::Host,
    rows::{Rows, around, holds_section, rising},
    sources::Source,
    store::{Item, items_of, write_para},
    xml::El,
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    ops::Range,
    sync::Arc,
};
use write_cite::{
    Citation, Cite, Display, Entry, Item as SourceItem, Locale, Looks, Run, Shape, Shelf, Style, Way, Works, from_rtf,
    to_rtf,
};

/// The name of the style for the entries of a list.
const LIST_STYLE: &str = "Bibliography";
pub(crate) const LIST: &str = "BIBL";
/// What a list says that has no entries.
const NOTHING: &str = "There are no sources in this document.";

/// A style with the words of a language.
pub(crate) struct Citer {
    of: CiteStyle,
    /// The text of a style that came with the document.
    own: Option<String>,
    style: Style,
    locale: Locale,
}

/// A list of sources in the text.
struct SourceList {
    field: Field<Pos>,
    /// Sources by their addresses: those that it has although nothing cites them, those that it leaves out, and those
    /// whose entries the writer wrote.
    uncited: Vec<Vec<String>>,
    omitted: Vec<Vec<String>>,
    custom: Vec<(Vec<String>, String)>,
}

/// When the list of sources has a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    /// When something cites it.
    Cited,
    Always,
    Never,
}

/// A line of a list of sources.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    /// The key of its source.
    id: String,
    text: Vec<Run>,
    /// Nothing is known about its source, so that its text is only the number that it has, if the style gives it one.
    bare: bool,
}

impl Line {
    fn of(e: &Entry, aligned: bool) -> Line {
        Line { id: e.id.clone(), text: joined(e, aligned), bare: false }
    }

    /// Its letters as a paragraph has them, where tabs are none.
    fn letters(&self) -> String {
        self.text.iter().flat_map(|r| r.text.chars()).filter(|c| !matches!(c, '\t' | '\n')).collect()
    }

    /// Whether a text begins with its number.
    fn numbers(&self, text: &str) -> bool {
        let number = self.letters();
        let rest = text.strip_prefix(&number).filter(|_| self.bare && !number.is_empty());
        rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
    }

    /// The same with nothing but its number.
    fn stripped(mut self) -> Line {
        let all: Vec<char> = self.text.iter().flat_map(|r| r.text.chars()).collect();
        let from = all.iter().position(char::is_ascii_digit);
        let mut left = from.map_or(0, |from| from + all[from..].iter().take_while(|c| c.is_ascii_digit()).count());
        for r in &mut self.text {
            r.text = r.text.chars().take(left).collect();
            left -= r.text.chars().count();
        }
        self.text.retain(|r| !r.text.is_empty());
        self.bare = true;
        self
    }
}

/// What a style makes of the citations of a document.
struct Shown {
    texts: Vec<Vec<Run>>,
    lists: Vec<Vec<Line>>,
    shape: Shape,
    /// The sources about which nothing is known, but whose texts say something else than their numbers.
    unknown: HashSet<String>,
}

/// What the text of a citation depends on.
#[derive(PartialEq)]
enum Sign {
    Cite(String),
    Note(NoteRef),
}

fn signs(blocks: &[Block]) -> Vec<Sign> {
    let mut out = Vec::new();
    let mut read = |p: &Arc<Para>| {
        let mut here: Vec<(usize, Sign)> = NoteRef::all_in(p).map(|(at, note, _)| (at, Sign::Note(note))).collect();
        if p.has_fields() {
            // A list begins in one paragraph and ends in another.
            let ours = |f: &Field| of_zotero(&f.code).is_some();
            here.extend(p.fields_begun().into_iter().filter(ours).map(|f| (f.range.start, Sign::Cite(f.code))));
            here.extend(cite_boxes(p).map(|(at, o)| (at, Sign::Cite(o.xml.to_string()))));
            here.sort_by_key(|s| s.0);
        }
        out.extend(here.into_iter().map(|s| s.1));
    };
    blocks.iter().for_each(|b| b.each_para(&mut read));
    out
}

/// Whether a change has nothing to do with citations.
fn is_apart(was: &Snapshot, now: &Snapshot) -> bool {
    let none = Vec::new();
    Arc::ptr_eq(&was.properties, &now.properties)
        && Arc::ptr_eq(&was.sources, &now.sources)
        && now.stories.iter().enumerate().all(|(n, new)| {
            let (old, new) = (was.stories.get(n).map_or(&none, |s| &s.blocks), &new.blocks);
            let head = old.iter().zip(new).take_while(|(a, b)| a.same(b)).count();
            let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a.same(b)).count();
            signs(&old[head..old.len() - tail]) == signs(&new[head..new.len() - tail])
        })
}

fn addresses(v: &Value) -> Vec<String> {
    match v {
        Value::Array(all) => all.iter().filter_map(|u| u.as_str().map(str::to_string)).collect(),
        Value::String(one) => vec![one.clone()],
        _ => Vec::new(),
    }
}

/// Whether the code of a field is that of a list of sources.
pub(crate) fn is_source_list(code: &str) -> bool {
    of_zotero(code).is_some_and(|c| c.split_whitespace().next() == Some(LIST))
}

impl Snapshot {
    fn source_lists(&self) -> Vec<SourceList> {
        let read = |field: Field<Pos>| {
            let code = json_in(&field.code, &[LIST])?;
            let all = |name: &str| code[name].as_array().into_iter().flatten().cloned().collect::<Vec<_>>();
            let custom = |v: &Value| Some((addresses(&v[0]), v[1].as_str()?.to_string()));
            Some(SourceList {
                field,
                uncited: all("uncited").iter().map(addresses).collect(),
                omitted: all("omitted").iter().map(addresses).collect(),
                custom: all("custom").iter().filter_map(custom).collect(),
            })
        };
        self.body().fields().into_iter().filter_map(read).collect()
    }
}

/// What is known about a source, for a style to write.
fn item(key: &str, data: &Map<String, Value>) -> Option<SourceItem> {
    let mut item = SourceItem::read(&Value::Object(data.clone()))?;
    item.set_id(key);
    Some(item)
}

/// All sources of a document. What a citation says about one goes before what is kept about it.
fn items(kept: &[Source], cited: &Cited) -> Vec<SourceItem> {
    let told = cited.sources.iter().filter(|s| !s.data.is_empty() || is_bare(s, kept));
    kept.iter().chain(told).filter_map(|s| item(&s.key, &s.data)).collect()
}

/// Whether nothing but its address is known about a source that is cited.
fn is_bare(s: &Source, kept: &[Source]) -> bool {
    s.data.is_empty() && !kept.iter().any(|k| k.key == s.key)
}

/// What a style makes of a few sources.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleSample {
    pub citation: Vec<Run>,
    /// The lines of a list, if the style has one.
    pub entries: Vec<Vec<Run>>,
}

impl StyleSample {
    /// Shows a style with these sources, of which a citation names the first two. `own` is the text of a style that
    /// is not among those that Write has.
    pub fn of(style: &CiteStyle, own: Option<&str>, sources: &[Map<String, Value>]) -> Option<StyleSample> {
        let citer = Citer::read(style.clone(), own.map(str::to_string))?;
        let items: Vec<_> = sources.iter().enumerate().filter_map(|(n, s)| item(&n.to_string(), s)).collect();
        let works = Works::new(&citer.style, &citer.locale, &items);
        let cites = items.iter().take(2).map(|i| Cite::of(&i.id())).collect();
        let note = u32::from(citer.of.notes.is_some());
        let all: Vec<_> = items.iter().map(SourceItem::id).collect();
        let list = works.list(&[Citation { cites, note, ..Citation::default() }], &all);
        let aligned = list.shape().aligned;
        Some(StyleSample {
            citation: list.citation(0),
            entries: list.entries(&[]).iter().map(|e| joined(e, aligned)).collect(),
        })
    }
}

impl Citer {
    fn read(of: CiteStyle, own: Option<String>) -> Option<Citer> {
        let shelf = Shelf::get();
        let style = match &own {
            Some(xml) => shelf.read_own(xml).ok()?.1,
            None => shelf.style(&of.id)?,
        };
        let locale = shelf.locale(&style, &of.language);
        Some(Citer { of, own, style, locale })
    }

    fn work_out(&self, snap: &Snapshot, cited: &Cited, lists: &[SourceList]) -> Shown {
        let kept = snap.kept_sources();
        let key = |addresses: &Vec<String>| {
            let kept = || kept.iter().find(|s| addresses.contains(&s.key)).map(|s| s.key.clone());
            cited.key_of(addresses).or_else(kept)
        };
        let items = items(&kept, cited);
        let works = Works::new(&self.style, &self.locale, &items);
        let citations: Vec<_> = cited.all.iter().map(|c| c.citation.clone()).collect();
        let others: Vec<String> = lists.iter().flat_map(|l| &l.uncited).filter_map(key).collect();
        let all = works.list(&citations, &others);
        let numbered = self.style.about().way == Way::Number;
        let bare: Vec<&String> = cited.sources.iter().filter(|s| is_bare(s, &kept)).map(|s| &s.key).collect();
        let aligned = all.shape().aligned;
        let entries = |l: &SourceList| {
            let without: Vec<String> = l.omitted.iter().filter_map(key).collect();
            let mut entries = all.entries(&without);
            for (addresses, text) in &l.custom {
                let key = key(addresses);
                entries.iter_mut().filter(|e| Some(&e.id) == key.as_ref()).for_each(|e| e.runs = from_rtf(text));
            }
            let mut out: Vec<Line> = entries.iter().map(|e| Line::of(e, aligned)).collect();
            if numbered {
                return out.into_iter().map(|l| if bare.contains(&&l.id) { l.stripped() } else { l }).collect();
            }
            out.retain(|l| !bare.contains(&&l.id));
            let left = bare.iter().filter(|k| !without.contains(k));
            out.extend(left.map(|k| Line { id: k.to_string(), text: Vec::new(), bare: true }));
            out
        };
        Shown {
            texts: (0..citations.len()).map(|n| all.citation(n)).collect(),
            lists: lists.iter().map(entries).collect(),
            shape: all.shape(),
            unknown: if numbered { HashSet::new() } else { bare.iter().map(|k| k.to_string()).collect() },
        }
    }
}

/// The properties that make letters look as a style wants, and the names under which they are kept.
pub(crate) const LOOKS: [&str; 7] = ["b", "bCs", "i", "iCs", "smallCaps", "u", "vertAlign"];

/// Where something stands in the order in which one reads a document: the paragraph and the place in it, and for a note
/// these where the text refers to it, and then those in the note.
pub(crate) type Place = (usize, usize, Option<(usize, usize)>);

/// The order in which one reads the text and its notes.
pub(crate) struct Order {
    paras: IdMap<usize>,
    notes: HashMap<NoteRef, Place>,
    /// The notes that paragraphs are in, and which ones of them they are.
    inside: IdMap<(NoteRef, usize)>,
}

impl Order {
    pub fn of(snap: &Snapshot) -> Order {
        let mut out = Order { paras: IdMap::default(), notes: HashMap::new(), inside: IdMap::default() };
        for (n, p) in snap.body().paras().into_iter().enumerate() {
            out.paras.insert(p.id, n);
            for (at, note, _) in NoteRef::all_in(p) {
                out.notes.entry(note).or_insert((n, at, None));
            }
        }
        for (note, group) in snap.all_notes() {
            let paras = group.paras().into_iter().enumerate();
            out.inside.extend(paras.map(|(n, p)| (p.id, (note.clone(), n))));
        }
        out
    }

    /// Where a place comes. `None` for what is neither in the text nor in a note that it refers to.
    pub fn place(&self, pos: Pos) -> Option<Place> {
        if let Some(n) = self.paras.get(&pos.para) {
            return Some((*n, pos.at, None));
        }
        let (note, n) = self.inside.get(&pos.para)?;
        self.notes.get(note).map(|p| (p.0, p.1, Some((*n, pos.at))))
    }

    /// The note that a paragraph is in.
    pub fn note_with(&self, para: NodeId) -> Option<NoteRef> {
        self.inside.get(&para).map(|n| n.0.clone())
    }

    /// The notes that the text refers to, with the places where it does.
    pub fn notes(&self) -> Vec<(Place, NoteRef)> {
        self.notes.iter().map(|(note, place)| (*place, note.clone())).collect()
    }
}

/// How letters look that a style wants to look like this, where the rest of the text looks like `base`.
fn dressed(base: &Props, l: Looks) -> Props {
    let mut out = base.clone();
    let mut put = |on: bool, keys: &[&str], value: &str| {
        for k in keys.iter().filter(|_| on) {
            out = out.with(k, Some(&format!("<w:{k}{value}/>")));
        }
    };
    put(l.bold, &["b", "bCs"], "");
    put(l.italic, &["i", "iCs"], "");
    put(l.small_caps, &["smallCaps"], "");
    put(l.underline, &["u"], " w:val=\"single\"");
    put(l.raised, &["vertAlign"], " w:val=\"superscript\"");
    put(l.lowered, &["vertAlign"], " w:val=\"subscript\"");
    out
}

/// How the letters of a citation look without what its style wants: like the text around it.
fn base_of(p: &Para, field: &Field<Pos>) -> Props {
    let mark = p.run_at(field.range.start.at).map(|r| r.props.clone()).unwrap_or_default();
    let range = field.result.start.at..field.result.end.at;
    let first = p.seen_in(range).first().and_then(|s| p.run_at(s.0)).map(|r| r.props.clone());
    let base = first.map(|first| LOOKS.iter().fold(first, |b, k| b.with(k, mark.get(k)))).unwrap_or(mark);
    base.with("vertAlign", None)
}

/// Whether two letters look the same in all that a style can ask for.
fn look_alike(a: &Props, b: &Props) -> bool {
    LOOKS.iter().all(|k| a.get(k) == b.get(k))
}

/// The letters of a text with their looks.
fn letters(runs: &[Run], base: &Props) -> Vec<Item> {
    let dressed = runs.iter().map(|r| (r, dressed(base, r.looks)));
    dressed.flat_map(|(r, props)| r.text.chars().map(move |c| Item::letter(c, &props))).collect()
}

/// An entry of a list as one text. Its first part stands before a tab if the others stand in line after it.
fn joined(entry: &Entry, aligned: bool) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut before: Option<Display> = None;
    for r in &entry.runs {
        let sign = match (before, r.display) {
            (a, b) if a == b => "",
            (Some(Display::LeftMargin), _) if aligned => "\t",
            (None, Some(Display::LeftMargin | Display::RightInline)) => "",
            (Some(Display::LeftMargin | Display::RightInline), None) => "",
            _ => "\n",
        };
        if !sign.is_empty() && !out.is_empty() {
            out.push(Run { text: sign.into(), looks: Looks::default(), display: None });
        }
        before = r.display;
        out.push(Run { display: None, ..r.clone() });
    }
    out
}

impl Document {
    /// The style that citations are written in, if there is one that is known.
    pub(crate) fn citer(&mut self) -> Option<Arc<Citer>> {
        self.citer_of(&self.snapshot().cite_style()?)
    }

    /// One that the document could have.
    fn citer_of(&mut self, of: &CiteStyle) -> Option<Arc<Citer>> {
        let own = self.snapshot().own_cite_style(&of.id);
        if let Some(known) = self.citer.as_ref().filter(|c| c.of == *of && c.own == own) {
            return Some(known.clone());
        }
        self.citer = Some(Arc::new(Citer::read(of.clone(), own)?));
        self.citer.clone()
    }

    /// What a citation of these sources at a place would say in a style, if that is known. If one begins there, that
    /// is the one that would say it.
    pub fn preview_citation(&mut self, style: &CiteStyle, at: Pos, cites: &[Cite]) -> Option<Vec<Run>> {
        let citer = self.citer_of(style)?;
        let snap = self.snapshot();
        let cited = snap.cited();
        let items = items(&snap.kept_sources(), &cited);
        let works = Works::new(&citer.style, &citer.locale, &items);
        let mut all: Vec<_> = cited.all.iter().map(|c| c.citation.clone()).collect();
        let n = match cited.all.iter().position(|c| c.field.range.start == at) {
            Some(n) => n,
            None => {
                let n = snap.citations_before(at, &cited);
                // Its note comes after those before it.
                let last = cited.all[..n].iter().map(|c| c.citation.note).max().unwrap_or(0);
                let note = if citer.of.notes.is_some() { last + 1 } else { 0 };
                all.insert(n, Citation { note, ..Citation::default() });
                n
            }
        };
        all[n].cites = cites.to_vec();
        Some(works.list(&all, &[]).citation(n))
    }

    /// What the list of sources would say in a style about one that does not have to be in the document.
    pub fn preview_entry(&mut self, style: &CiteStyle, data: &Map<String, Value>) -> Option<Vec<Run>> {
        let citer = self.citer_of(style)?;
        let items = [item("source", data)?];
        let works = Works::new(&citer.style, &citer.locale, &items);
        let list = works.list(&[], &["source".into()]);
        list.entries(&[]).first().map(|e| joined(e, list.shape().aligned))
    }
}

impl Snapshot {
    /// Whether the text has a list of its sources.
    pub fn has_source_list(&self) -> bool {
        !self.source_lists().is_empty()
    }

    /// When the list of sources has a source. `None` if there is no such list.
    pub fn listed(&self, key: &str) -> Option<Listed> {
        let (list, addresses) = (self.source_lists().into_iter().next()?, self.addresses_of(key));
        let among = |all: &[Vec<String>]| all.iter().flatten().any(|a| addresses.contains(a));
        Some(match (among(&list.omitted), among(&list.uncited)) {
            (true, _) => Listed::Never,
            (_, true) => Listed::Always,
            _ => Listed::Cited,
        })
    }

    /// How many citations come before a place.
    fn citations_before(&self, at: Pos, cited: &Cited) -> usize {
        let order = Order::of(self);
        let here = order.place(at);
        cited.all.iter().take_while(|c| order.place(c.start()) < here).count()
    }

    /// All addresses that citations have for a source.
    fn addresses_of(&self, key: &str) -> Vec<String> {
        let mut out = self.cited().addresses_of(key);
        if !out.iter().any(|a| a == key) {
            out.push(key.into());
        }
        out
    }
}

impl Editor<'_> {
    /// Tells all lists when they have a source.
    pub fn list_source(&mut self, key: &str, listed: Listed, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let addresses = snap.addresses_of(key);
        for list in snap.source_lists() {
            let Some(mut code) = json_in(&list.field.code, &[LIST]) else { continue };
            for (name, wants) in [("uncited", listed == Listed::Always), ("omitted", listed == Listed::Never)] {
                let mut all: Vec<Value> = code[name].as_array().cloned().unwrap_or_default();
                all.retain(|v| !self::addresses(v).iter().any(|a| addresses.contains(a)));
                all.extend(wants.then(|| json!([key])));
                code[name] = Value::Array(all);
            }
            let head = self.para(list.field.range.start.para)?;
            self.set_code(head.id, &list.field.first_part(head.len()), &with_json(&list.field.code, &code), moved)?;
        }
        Ok(())
    }

    /// Writes all citations and lists of sources anew, also those that a change has nothing to do with. Only what the
    /// writer changed by hand stays.
    pub fn renew_citations(&mut self) -> Result<Vec<Moved>> {
        self.freshen_cites(None)
    }

    /// Brings citations and lists of sources up to date. `was` is the document as it was when they were that last:
    /// what a change since then has nothing to do with stays as it is. Without it all are written anew.
    pub(crate) fn freshen_cites(&mut self, was: Option<&Snapshot>) -> Result<Vec<Moved>> {
        let (snap, mut out) = (self.snapshot().clone(), Vec::new());
        if was.is_some_and(|was| is_apart(was, &snap)) {
            return Ok(out);
        }
        let other_style = was.is_some_and(|was| was.cites_unlike(&snap));
        let was = was.filter(|_| !other_style);
        let Some(citer) = self.citer() else { return Ok(out) };
        let work_out = |snap: &Snapshot| {
            let (cited, lists) = (snap.cited(), snap.source_lists());
            let shown = citer.work_out(snap, &cited, &lists);
            (cited, lists, shown)
        };
        let (cited, lists, shown) = work_out(&snap);
        let before = was.map(work_out);
        // What each citation said before, by its code. The same one can be there more than once.
        let mut said: HashMap<&str, VecDeque<&Vec<Run>>> = HashMap::new();
        if let Some((cited, _, shown)) = &before {
            for (c, text) in cited.all.iter().zip(&shown.texts) {
                said.entry(&c.field.code).or_default().push_back(text);
            }
        }
        let mut stale = Vec::new();
        for (c, text) in cited.all.iter().zip(&shown.texts) {
            let was = said.get_mut(c.field.code.as_str()).and_then(VecDeque::pop_front);
            let known = c.citation.cites.iter().all(|cite| !shown.unknown.contains(&cite.id));
            if was != Some(text) && !c.own && known && !c.citation.cites.is_empty() {
                stale.push((c, text));
            }
        }
        // From the end on, so that the places of those before stay the same.
        for (c, text) in stale.into_iter().rev() {
            self.write_citation(c, text, &mut out)?;
        }
        if !lists.is_empty() && other_style {
            self.list_style(&shown, true)?;
        }
        let same = before.as_ref().filter(|b| b.1.len() == lists.len());
        for (n, (list, entries)) in lists.iter().zip(&shown.lists).enumerate().rev() {
            let before = same.map(|b| &b.2.lists[n]);
            self.write_list(&snap, list, entries, before, &shown, &mut out)?;
        }
        Ok(out)
    }

    /// Lets a citation show a text, and keeps in it that this is what its style wants.
    fn write_citation(&mut self, c: &InText, text: &[Run], out: &mut Vec<Moved>) -> Result<()> {
        let (field, para) = (&c.field, c.field.range.start.para);
        if c.host.is_none() {
            if self.para(para)?.struck(field.range.start.at) {
                return Ok(());
            }
            self.say(field, text, out)?;
        }
        let mut code = c.code.clone();
        if !code["properties"].is_object() {
            code["properties"] = json!({});
        }
        let plain: String = text.iter().map(|r| r.text.as_str()).collect();
        code["properties"]["formattedCitation"] = json!(to_rtf(text));
        code["properties"]["plainCitation"] = json!(plain);
        code["properties"]["noteIndex"] = json!(c.citation.note);
        let code = with_json(&field.code, &code);
        match c.host {
            Some(host) => self.tell_in_box(host, field, Some(&code), Some(text)),
            None => self.set_code(para, &field.within(), &code, out),
        }
    }

    /// Gives a field in a box another code, and lets it show another text.
    pub(crate) fn tell_in_box(
        &mut self,
        host: Host,
        field: &Field<Pos>,
        code: Option<&str>,
        text: Option<&[Run]>,
    ) -> Result<()> {
        let change = |mut p: Para| {
            let f = field.within();
            if p.run_at(f.range.start).and_then(|r| r.obj.as_ref()).is_none_or(|o| o.name() != "w:fldChar") {
                return p;
            }
            if let Some(text) = text {
                let base = base_of(&p, field);
                p = p.with_letters(f.result.clone(), |_| letters(text, &base));
            }
            match code {
                Some(code) => {
                    let look = p.run_at(f.range.start).map(|r| r.props.clone()).unwrap_or_default();
                    let text = field_items(code, "", &look, &look).swap_remove(1);
                    p.spliced(f.range.start + 1..f.result.start - 1, [text])
                }
                None => p,
            }
        };
        let obj = self.para(host.at.para)?.run_at(host.at.at).and_then(|r| r.obj.clone());
        match obj.and_then(|o| o.with_change(host.nth, change)) {
            Some(xml) => self.replace_object(host.at, &xml),
            None => Ok(()),
        }
    }

    /// Lets a field in one paragraph show a text.
    pub(crate) fn say(&mut self, field: &Field<Pos>, text: &[Run], out: &mut Vec<Moved>) -> Result<()> {
        let base = base_of(&self.para(field.range.start.para)?, field);
        let from = self.room(field, out)?;
        let len = field.result.end.at - field.result.start.at;
        self.swap(from, len, &letters(text, &base), out)
    }

    /// Lets a list show entries that Write did not work out. With `anew` their lines stand as `shape` says also if the
    /// document has a style for them.
    pub(crate) fn show_entries(
        &mut self,
        snap: &Snapshot,
        field: &Field<Pos>,
        entries: Vec<Entry>,
        shape: Shape,
        anew: bool,
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let lines = entries.iter().map(|e| Line::of(e, shape.aligned)).collect();
        let shown = Shown { texts: Vec::new(), lists: vec![lines], shape, unknown: HashSet::new() };
        if anew {
            self.list_style(&shown, true)?;
        }
        let none = Vec::new;
        let list = SourceList { field: field.clone(), uncited: none(), omitted: none(), custom: Vec::new() };
        self.write_list(snap, &list, &shown.lists[0], None, &shown, out)
    }

    /// Puts letters in the place of others. What says the same and looks the same stays.
    fn swap(&mut self, from: Pos, len: usize, new: &[Item], out: &mut Vec<Moved>) -> Result<()> {
        let p = self.para(from.para)?;
        let seen = p.seen_in(from.at..from.at + len);
        let same =
            |s: &(usize, char), i: &Item| s.1 == i.ch && p.run_at(s.0).is_some_and(|r| look_alike(&r.props, &i.props));
        let head = seen.iter().zip(new).take_while(|(s, i)| same(s, i)).count();
        let rest = seen[head..].iter().rev().zip(new[head..].iter().rev());
        let tail = rest.take_while(|(s, i)| same(s, i)).count();
        let (gone, come) = (&seen[head..seen.len() - tail], &new[head..new.len() - tail]);
        let at = match (gone.first(), seen[..head].last()) {
            (Some(first), _) => first.0,
            (None, Some(last)) => last.0 + 1,
            (None, None) => seen.first().map_or(from.at, |s| s.0),
        };
        for (at, _) in gone.iter().rev() {
            self.take_object(Pos { at: *at, ..from })?;
            out.push(Moved::Text { at: Pos { at: *at, ..from }, old: 1, new: 0 });
        }
        let at = Pos { at, ..from };
        self.insert_items(at, come)?;
        out.push(Moved::Text { at, old: 0, new: come.len() });
        Ok(())
    }

    /// Brings a list up to date. `before` are the lines that it had before the change: those that say the same now
    /// stay as they are.
    fn write_list(
        &mut self,
        snap: &Snapshot,
        list: &SourceList,
        lines: &[Line],
        before: Option<&Vec<Line>>,
        shown: &Shown,
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let field = &list.field;
        let (head, tail) = (field.range.start.para, field.range.end.para);
        let blocks = around(&snap.body().blocks, head, tail).filter(|b| !holds_section(b));
        let first = snap.para(head).filter(|p| !p.struck(field.range.start.at));
        let (Some(blocks), Some(first)) = (blocks, first) else { return Ok(()) };
        if field.locked || field.result.start.para != head || !blocks.iter().all(|b| matches!(b, Block::Para(_))) {
            return Ok(());
        }
        // The paragraphs that show something of it.
        let mut rows: Vec<(NodeId, String)> = Vec::new();
        for b in blocks {
            let Block::Para(p) = b else { continue };
            let range = part_in(field, p);
            let text: String = p.seen_in(range).iter().map(|s| s.1).collect();
            if !text.trim().is_empty() {
                rows.push((p.id, text));
            }
        }
        // Each line belongs to the row that said it before, or that says it now.
        let old = before.filter(|b| b.len() == rows.len());
        if old.is_some_and(|b| b == lines) {
            return Ok(());
        }
        let was = old.and_then(|b| said_by(&rows, b, lines));
        let is_empty = rows.is_empty() || rows.len() == 1 && rows[0].1 == NOTHING;
        if was.is_none() && !is_empty && lines.iter().chain(old.into_iter().flatten()).any(|l| l.bare) {
            // Which rows are those of sources about which nothing is known cannot be told.
            return Ok(());
        }
        let row_of = |l: &Line| was.as_ref()?.iter().position(|w| w.id == l.id);
        let lines = arranged(lines, &rows, &row_of);
        let says = |row: usize, n: usize| match &was {
            Some(was) => was[row] == lines[n],
            None => rows[row].1 == lines[n].letters(),
        };
        let mut pairs = Vec::new();
        let mut free = 0..rows.len();
        // The first row holds the beginning of the field, so that it can only be that of the first entry.
        let slot = usize::from(rows.first().is_some_and(|r| r.0 == head));
        let mut kept = vec![None; lines.len()];
        if slot == 1 {
            free.start = 1;
            if !lines.is_empty() && says(0, 0) {
                kept[0] = Some(0);
            }
        }
        for n in slot..lines.len() {
            if let Some(row) = free.clone().find(|row| says(*row, n)) {
                pairs.push((n, row));
            }
        }
        for n in rising(&pairs) {
            kept[pairs[n].0] = Some(pairs[n].1);
        }
        if lines.len() == rows.len() && kept.iter().all(Option::is_some) {
            return Ok(());
        }
        let ids: Vec<NodeId> = rows.iter().map(|r| r.0).collect();
        let base = first.seen_in(part_in(field, first)).first().and_then(|s| first.run_at(s.0));
        let base = base.map(|r| LOOKS.iter().fold(r.props.clone(), |p, k| p.with(k, None))).unwrap_or_default();
        if lines.is_empty() {
            return match rows.len() == 1 && rows[0].1 == NOTHING {
                true => Ok(()),
                false => self.write_no_rows(field, &ids, NOTHING, &base, out),
            };
        }
        let id = self.list_style(shown, false)?;
        // What the writer chose for all entries holds for new ones too.
        let own = !rows.is_empty() && first.props.has("pStyle");
        let look = match own || rows.len() > 1 {
            true => first.props.with("sectPr", None),
            false => Props::default().with("pStyle", Some(&format!("<w:pStyle w:val=\"{id}\"/>"))),
        };
        let row = |l: &&Line| {
            // All that is known of some sources is what their rows say.
            let old = Some(l).filter(|l| l.bare).and_then(|l| {
                let row = row_of(l)?;
                let p = snap.para(rows[row].0)?;
                let was = was.as_ref()?[row].letters().chars().count();
                let own =
                    Para { id: NodeId::NONE, attrs: "".into(), props: p.props.with("sectPr", None), ..(**p).clone() };
                let own = own.with(items_of(p, 0).drain(part_in(field, p)).collect());
                let seen: Vec<usize> = own.seen_in(0..own.len()).iter().map(|s| s.0).take(was).collect();
                let number = seen.first().map_or(0, |from| *from)..seen.last().map_or(0, |last| last + 1);
                let plain = |props: &Props| l.letters().chars().map(|c| Item::letter(c, props)).collect();
                Some(if was > 0 { own.with_letters(number, plain) } else { own })
            });
            let new = || {
                let props = look.clone();
                let empty = Para { id: NodeId::NONE, attrs: "".into(), props, text: "".into(), runs: vec![] };
                empty.with(letters(&l.text, &base))
            };
            let mut out = String::new();
            write_para(&old.unwrap_or_else(new), &mut out);
            out
        };
        let formats = Formats::new(snap);
        let is_row = |p: &Para| {
            let style = formats.info(&formats.style_of(&p.props));
            style.is_some_and(|s| s.name.eq_ignore_ascii_case(LIST_STYLE))
        };
        let rows = Rows { old: ids, new: lines.iter().map(row).collect(), kept: &kept };
        self.write_rows(field, &rows, &is_row, out)
    }

    /// The style for entries, which the document gets if it does not have it yet. With `anew` its lines stand as the
    /// style of citations wants them also if it is there already.
    fn list_style(&mut self, shown: &Shown, anew: bool) -> Result<Arc<str>> {
        let shape = shown.shape;
        let first = |l: &Line| l.text.first().map_or(0, |r| r.text.chars().count() as u32);
        let margin = shown.lists.iter().flatten().map(first).max().unwrap_or(0);
        let formats = Formats::new(self.snapshot());
        let known = formats.named(LIST_STYLE).map(|s| s.id.clone());
        let draft = match &known {
            Some(id) => StyleDraft::of(self.snapshot(), id),
            None => StyleDraft::usual(&formats, LIST_STYLE),
        };
        let mut d = draft.ok_or_else(|| Error::Edit("there is no style for lists of sources".into()))?;
        // As far in as Zotero has it, which goes by the longest number.
        let room = |letters: u32| 24 + 120 * letters;
        // Longer numbers than there were before need more room.
        let now = d.para.el("ind").and_then(|e| e.attr("w:hanging")?.parse().ok());
        let outgrown = shape.aligned && (0..margin).any(|n| Some(room(n)) == now);
        if let Some(id) = known.filter(|_| !anew && !outgrown) {
            return Ok(id);
        }
        let spacing = El::new("w:spacing")
            .with("w:after", 240 * shape.gap)
            .with("w:line", 240 * shape.line)
            .with("w:lineRule", "auto");
        let indent = |by: u32| El::new("w:ind").with("w:left", by).with("w:hanging", by).to_string();
        let tab = |at: u32| El::new("w:tab").with("w:val", "left").with("w:pos", at);
        let (ind, tabs) = match (shape.hanging, shape.aligned) {
            (true, _) => (Some(indent(720)), None),
            (_, true) => (Some(indent(room(margin))), Some(El::new("w:tabs").child(tab(room(margin))).to_string())),
            _ => (None, None),
        };
        d.para = d.para.with("spacing", Some(&spacing.to_string()));
        d.para = d.para.with("ind", ind.as_deref()).with("tabs", tabs.as_deref());
        self.keep_style(&d)
    }
}

/// The line of `old` that each row of a list has said so far. The rows need not stand in the order that Write gives
/// them. `None` if it is not certain which of those are to go that are not among the lines now.
fn said_by<'a>(rows: &[(NodeId, String)], old: &'a [Line], now: &[Line]) -> Option<Vec<&'a Line>> {
    let mut free: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (n, l) in old.iter().enumerate().filter(|l| !l.1.bare) {
        free.entry(l.letters()).or_default().push_back(n);
    }
    let mut found: Vec<Option<usize>> = rows.iter().map(|r| free.get_mut(&r.1)?.pop_front()).collect();
    for (n, l) in old.iter().enumerate().filter(|l| l.1.bare) {
        if let Some(row) = (0..rows.len()).find(|row| found[*row].is_none() && l.numbers(&rows[*row].1)) {
            found[row] = Some(n);
        }
    }
    let taken: HashSet<usize> = found.iter().flatten().copied().collect();
    let left: Vec<usize> = (0..old.len()).filter(|n| !taken.contains(n)).collect();
    // The writer changed others by hand. They have the order in which they came.
    let stays = |n: &usize| now.iter().any(|l| l.id == old[*n].id);
    let mixed = left.iter().any(|n| old[*n].bare) && left.iter().any(stays) && !left.iter().all(stays);
    let mut left = left.into_iter();
    let line = |f: Option<usize>| &old[f.or_else(|| left.next()).expect("there is a row for each")];
    (!mixed).then(|| found.into_iter().map(line).collect())
}

/// The lines of a list in their order. Nothing tells where one belongs about whose source nothing is known, except
/// where its row is now. Without one it is left out.
fn arranged<'a>(
    lines: &'a [Line],
    rows: &[(NodeId, String)],
    row_of: &dyn Fn(&Line) -> Option<usize>,
) -> Vec<&'a Line> {
    let (loose, mut out): (Vec<&Line>, Vec<&Line>) = lines.iter().partition(|l| l.bare && l.text.is_empty());
    let mut loose: Vec<(usize, &Line)> = loose.into_iter().filter_map(|l| Some((row_of(l)?, l))).collect();
    loose.sort_by_key(|l| l.0);
    for (row, line) in loose {
        let mut at = out.iter().rposition(|l| row_of(l).is_some_and(|r| r < row)).map_or(0, |at| at + 1);
        // Among new ones it comes by its letters.
        let small = rows[row].1.to_lowercase();
        while out.get(at).is_some_and(|l| row_of(l).is_none() && l.letters().to_lowercase() < small) {
            at += 1;
        }
        out.insert(at, line);
    }
    out
}

/// The part of what a field shows that is in a paragraph.
fn part_in(field: &Field<Pos>, p: &Para) -> Range<usize> {
    let from = if p.id == field.result.start.para { field.result.start.at } else { 0 };
    let to = if p.id == field.result.end.para { field.result.end.at } else { p.len() };
    from..to
}

/// The code of a field with something else in its braces.
pub(crate) fn with_json(code: &str, json: &Value) -> String {
    let (from, to) = (code.find('{').unwrap_or(code.len()), code.rfind('}').map_or(code.len(), |at| at + 1));
    format!("{}{json}{}", &code[..from], &code[to..]).trim().to_string()
}
