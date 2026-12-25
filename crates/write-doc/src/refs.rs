//! Fields whose result comes from somewhere else in the document: the numbers of captions, and what is said
//! about headings, captions and other places.
use crate::{
    NoteRef, Pos, Snapshot,
    caption::key,
    code::Code,
    field::{Bookmark, Field, bookmarks},
    format::{Formats, heading_level},
    listing::is_filled,
    model::{Block, GroupKind, IdMap, NodeId, Obj, Para, Props, Story},
    numbering::Label,
    toc::apart,
    xml::El,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

/// How many letters a reference tells at most, and all of them together. Texts that tell each other again and again
/// would have no end otherwise.
const LONGEST: usize = 20_000;
const ALL: usize = 4_000_000;
/// How many references are followed that each tell another one.
const DEEPEST: usize = 40;

/// The page that something is on, and how its number shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageAt {
    /// Its place among the pages.
    pub page: usize,
    pub number: i32,
    pub format: Arc<str>,
    /// The number of the chapter with the sign after it, if it comes before that of the page.
    pub chapter: Arc<str>,
}

/// Tells the page that a place in the document is on.
pub type Pages<'a> = &'a dyn Fn(Pos) -> Option<PageAt>;

/// The fields of a document, and what they are about.
pub struct Refs<'a> {
    snap: &'a Snapshot,
    pub(crate) formats: &'a Formats,
    pages: Pages<'a>,
    /// Those of the text come first, and then those of headers, notes and the like.
    paras: Vec<Arc<Para>>,
    /// How many of them are in the text.
    body: usize,
    /// The objects that hold the paragraphs in boxes, by the places of these.
    boxes: BTreeMap<usize, Host>,
    /// Where each paragraph comes.
    order: IdMap<usize>,
    /// The fields in the order in which they begin.
    fields: Vec<Field<Pos>>,
    pub(crate) codes: Vec<Code>,
    /// The place of each note in the text, by the paragraphs of the note.
    notes: HashMap<usize, Place>,
    marks: OnceCell<HashMap<String, Bookmark>>,
    lists: Lists,
    counts: HashMap<usize, i32>,
    /// The numbers of each kind of caption, and where they are.
    kinds: HashMap<String, Vec<(Place, i32)>>,
    /// The texts that are known already. `None` for one that is being looked up.
    known: RefCell<HashMap<usize, Option<String>>>,
    /// The numbers of the notes, once one of them is asked for.
    numbers: OnceCell<HashMap<NoteRef, String>>,
    /// The styles that go by a name.
    named: RefCell<HashMap<String, Rc<HashSet<String>>>>,
    /// How many letters references can still tell, and how many of them are being looked up.
    left: Cell<usize>,
    depth: Cell<usize>,
}

/// Where something comes in the text: the paragraph, by its place among all, and the letter in it.
pub(crate) type Place = (usize, usize);

/// Where the box with a paragraph in it belongs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Host {
    pub at: Pos,
    /// Which one of the paragraphs in the boxes of the object it is.
    pub nth: usize,
}

/// How a paragraph number is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// With those of the levels above.
    Whole,
    /// As it stands there.
    Own,
    /// As far as it differs from the numbers where it is told.
    Near,
}

fn way(code: &Code) -> Option<Way> {
    [('n', Way::Own), ('r', Way::Near), ('w', Way::Whole)].into_iter().find(|(s, _)| code.has(*s)).map(|w| w.1)
}

impl<'a> Refs<'a> {
    pub fn new(snap: &'a Snapshot, formats: &'a Formats, pages: Pages<'a>) -> Self {
        let mut fields: Vec<_> = snap.stories.iter().flat_map(|s| s.fields()).collect();
        // A table of contents or an index can list anything in a box.
        let lists = |f: &Field<Pos>| is_filled(&f.name());
        let (mut paras, boxes) = with_boxes(snap.body(), fields.iter().any(lists));
        let body = paras.len();
        paras.extend(snap.stories[1..].iter().flat_map(|s| s.paras()).cloned());
        let order: IdMap<usize> = paras.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let in_boxes = || boxes.keys().map(|place| &paras[*place]);
        for p in in_boxes() {
            fields.extend(p.fields().into_iter().map(|f| f.of_para(p.id)));
        }
        fields.sort_by_key(|f| (order[&f.range.start.para], f.range.start.at));
        let codes: Vec<Code> = fields.iter().map(Field::parts).collect();
        let mut out = Refs {
            snap,
            formats,
            pages,
            paras,
            body,
            boxes,
            order,
            fields,
            marks: OnceCell::new(),
            notes: HashMap::new(),
            lists: Lists::default(),
            counts: HashMap::new(),
            kinds: HashMap::new(),
            known: RefCell::default(),
            numbers: OnceCell::new(),
            named: RefCell::default(),
            left: Cell::new(ALL),
            depth: Cell::new(0),
            codes,
        };
        if out.fields.last().is_some_and(|f| out.place(f.range.start).0 >= body) {
            out.notes = out.notes();
        }
        let told = |c: &Code| c.name == "TOC" || c.name.ends_with("REF") && (way(c).is_some() || c.has('s'));
        if out.codes.iter().any(told) {
            out.lists = Lists::new(formats, snap.body(), &out.order);
        }
        (out.counts, out.kinds) = out.count();
        out
    }

    pub fn fields(&self) -> &[Field<Pos>] {
        &self.fields
    }

    pub(crate) fn place(&self, pos: Pos) -> Place {
        (self.order[&pos.para], pos.at)
    }

    /// Where in the document something is. A place in a box is that of the box.
    fn outside(&self, pos: Pos) -> Pos {
        self.boxes.get(&self.order[&pos.para]).map_or(pos, |h| h.at)
    }

    pub(crate) fn page_at(&self, pos: Pos) -> Option<PageAt> {
        (self.pages)(self.outside(pos))
    }

    /// Where the box with a paragraph in it belongs. `None` for one that is in no box.
    pub(crate) fn host(&self, place: usize) -> Option<Host> {
        self.boxes.get(&place).copied()
    }

    /// The paragraphs of the text that are in no box, with their places.
    fn unboxed(&self) -> impl Iterator<Item = (usize, &Arc<Para>)> {
        self.paras[..self.body].iter().enumerate().filter(|(i, _)| !self.boxes.contains_key(i))
    }

    /// Where the reader of the text comes past a field. That of a note is where the text refers to it. A header
    /// has no such place.
    pub(crate) fn passed(&self, n: usize) -> Option<Place> {
        let place = self.place(self.fields[n].range.start);
        if place.0 < self.body { Some(place) } else { self.notes.get(&place.0).copied() }
    }

    fn notes(&self) -> HashMap<usize, Place> {
        let mut marks = HashMap::new();
        for (i, p) in self.unboxed() {
            for (at, r) in p.spans() {
                let Some(o) = &r.obj else { continue };
                if let Some(kind) = o.name().strip_suffix("Reference")
                    && let Some(id) = o.el().and_then(|e| e.attr("w:id").map(str::to_string))
                {
                    marks.entry((kind.to_string(), id)).or_insert((i, at));
                }
            }
        }
        let mut out = HashMap::new();
        for b in self.snap.stories[1..].iter().flat_map(|s| &s.blocks) {
            let Block::Group(g) = b else { continue };
            if g.kind == GroupKind::Note
                && let Some(place) = marks.get(&(g.shell.clone(), g.attr("w:id").unwrap_or_default()))
            {
                b.each_para(&mut |p| _ = out.insert(self.order[&p.id], *place));
            }
        }
        out
    }

    /// What a field shows, by its place among the fields. `None` for one that is of another kind or that is
    /// about something that is not there.
    pub fn text(&self, n: usize) -> Option<String> {
        if let Some(known) = self.known.borrow().get(&n) {
            return known.clone();
        }
        self.known.borrow_mut().insert(n, None);
        let code = &self.codes[n];
        let text = match code.name.as_str() {
            "SEQ" => self.counts.get(&n).map(|v| match code.has('h') && code.format().is_none() {
                true => String::new(),
                false => code.number(*v, "decimal"),
            }),
            "REF" | "STYLEREF" if self.depth.get() < DEEPEST => {
                self.depth.update(|d| d + 1);
                let told = self.told(n);
                self.depth.update(|d| d - 1);
                let left = told.as_ref().and_then(|t| self.left.get().checked_sub(t.len()));
                left.and_then(|left| {
                    self.left.set(left);
                    told
                })
            }
            "PAGEREF" => self.page(n),
            "NOTEREF" => self.note(n),
            _ => None,
        };
        self.known.borrow_mut().insert(n, text.clone());
        text
    }

    /// Whether there is something that a field of the document says.
    pub(crate) fn tells(&self, f: &Field<Pos>) -> bool {
        let start = self.place(f.range.start);
        let n = self.fields.partition_point(|f| self.place(f.range.start) < start);
        self.text(n).is_some()
    }

    /// What a reference says.
    fn told(&self, n: usize) -> Option<String> {
        let (code, here) = (&self.codes[n], self.passed(n));
        let to = match code.name.as_str() {
            "REF" => self.marked(code.arg()?)?,
            _ => self.styled(code.arg()?, here?.0)?,
        };
        let there = self.place(to.start);
        let mut out = Vec::new();
        let short = code.name == "STYLEREF" && code.has('s');
        if let Some(way) = way(code).or(short.then_some(Way::Own)) {
            if there.0 >= self.body {
                return None;
            }
            // In a header there is no number to tell it apart from.
            let way = if here.is_none() && way == Way::Near { Way::Whole } else { way };
            let between = code.after('d').unwrap_or_default();
            out.push(self.lists.number(there.0, here.map_or(0, |h| h.0), way, short || code.has('t'), between));
        }
        if code.has('p') {
            let here = here.filter(|_| there.0 < self.body)?;
            out.push(beside(there < here).into());
        }
        if out.is_empty() {
            // One that is a part of what it says would grow each time.
            if (there..self.place(to.end)).contains(&self.place(self.fields[n].range.start)) {
                return None;
            }
            // What it is about can be there without any text. It keeps what it said before then.
            let text = self.said(&to).filter(|t| !t.is_empty())?;
            out.push(match code.name.as_str() {
                "STYLEREF" => text.trim_end().replace('\u{a0}', " "),
                _ => text,
            });
        }
        Some(code.cased(out.join(" ")))
    }

    /// All text in the style that a field asks for, by its paragraphs, or the numbers that these have.
    pub fn styled_texts(&self, code: &Code) -> Vec<(NodeId, String)> {
        let ids = code.arg().map(|a| self.styles(a)).unwrap_or_default();
        let short = code.has('s').then_some(Way::Own);
        let tell = |(n, p): (usize, &Arc<Para>)| {
            if !ids.contains(&*self.formats.style_of(&p.props)) {
                return None;
            }
            let text = match way(code).or(short) {
                Some(Way::Own) => self.lists.number(n, n, Way::Own, code.has('s') || code.has('t'), ""),
                Some(_) => self.lists.number(n, n, Way::Whole, code.has('t'), code.after('d').unwrap_or_default()),
                None => {
                    let whole = Pos { para: p.id, at: 0 }..Pos { para: p.id, at: p.len() };
                    self.said(&whole)?.trim_end().replace('\u{a0}', " ")
                }
            };
            (!text.trim().is_empty()).then(|| (p.id, code.cased(text)))
        };
        self.unboxed().filter_map(tell).collect()
    }

    /// The page of a place, or how that lies from here when it is on the same page (FD-10).
    fn page(&self, n: usize) -> Option<String> {
        let (code, here) = (&self.codes[n], self.fields[n].range.start);
        let to = self.marked(code.arg()?)?.start;
        let page = self.page_at(to)?;
        if code.format().is_some() || code.after('#').is_some() {
            return Some(code.number(page.number, "decimal"));
        }
        let number = self.page_of(to)?;
        if !code.has('p') {
            return Some(number);
        }
        // A note and the text are never on the same page for this.
        let (there, from) = (self.place(to), self.place(here));
        let in_text = there.0 < self.body && from.0 < self.body;
        let same = in_text && self.page_at(here).is_some_and(|p| p.page == page.page);
        Some(code.cased(if same { beside(there < from).into() } else { format!("on page {number}") }))
    }

    /// The mark of the first note that a bookmark is around, with its place.
    fn marked_note(&self, code: &Code) -> Option<(Pos, String)> {
        let to = self.marked(code.arg()?)?;
        let p = self.para(to.start.para)?;
        let end = if to.end.para == p.id { to.end.at } else { p.len() };
        let (at, note, own) = NoteRef::all_in(p).find(|n| (to.start.at..end).contains(&n.0))?;
        let mark = match own {
            true => {
                let mark = p.note_marks().into_iter().find(|m| m.start == at)?;
                p.seen_in(mark).into_iter().map(|c| c.1).collect()
            }
            false => self.numbers.get_or_init(|| self.snap.note_numbers(self.pages)).get(&note)?.clone(),
        };
        Some((Pos { para: p.id, at }, mark))
    }

    /// What a reference to a note says. What Word does with `\p` here is not known, so such a one stays as it is.
    fn note(&self, n: usize) -> Option<String> {
        let code = &self.codes[n];
        let mark = self.marked_note(code).filter(|_| !code.has('p'))?.1;
        (!mark.is_empty()).then(|| code.cased(mark))
    }

    /// How the letters of a reference differ from others where it takes them from, unless it has a look of its own.
    pub(crate) fn looks(&self, n: usize) -> Option<Vec<Props>> {
        let code = &self.codes[n];
        if code.name == "NOTEREF" {
            let (at, mark) = self.marked_note(code).filter(|_| code.has('f'))?;
            let look = self.para(at.para)?.run_at(at.at)?.props.get("rStyle")?.to_string();
            return Some(vec![Props::default().with("rStyle", Some(&look)); mark.chars().count()]);
        }
        let own = ["mergeformat", "charformat"];
        let plain = way(code).is_none() && !code.has('p') && !code.all('*').any(|f| own.contains(&&*f.to_lowercase()));
        let to = self.marked(code.arg()?).filter(|_| code.name == "REF" && plain)?;
        let p = self.para(to.start.para)?;
        let apart = apart(self.formats, p);
        let look = |at| p.run_at(at).map(|r| apart(&r.props)).unwrap_or_default();
        Some(self.letters(&to)?.into_iter().map(|(_, at)| look(at)).collect())
    }

    /// The text of a part of a paragraph, with what the fields in it show now.
    fn said(&self, range: &Range<Pos>) -> Option<String> {
        Some(self.letters(range)?.into_iter().map(|l| l.0).collect())
    }

    /// The same by letters, each with a place where the text has its look.
    pub(crate) fn letters(&self, range: &Range<Pos>) -> Option<Vec<(char, usize)>> {
        let (from, to) = (range.start, range.end);
        if from.para != to.para {
            return None;
        }
        let p = &self.paras[self.order[&from.para]];
        let mut out = Vec::new();
        let seen = p.seen_in(from.at..to.at);
        let as_it_is = |range: Range<usize>| {
            let place = |at: usize| seen.partition_point(|s| s.0 < at);
            seen[place(range.start)..place(range.end).max(place(range.start))].iter().map(|(at, c)| (*c, *at))
        };
        let (mut at, mut code_to) = (from.at, 0);
        let first = self.fields.partition_point(|f| self.place(f.range.start) < self.place(from));
        for (n, f) in self.fields.iter().enumerate().skip(first).take_while(|(_, f)| f.range.start.para == p.id) {
            let inside = f.range.end.para == p.id && f.range.start.at >= at && f.range.end.at <= to.at;
            // One in the code of another is told to Word only.
            if f.range.start.at < code_to {
                continue;
            }
            if inside
                && !f.locked
                && let Some(text) = self.text(n)
            {
                out.extend(as_it_is(at..f.range.start.at));
                let look = as_it_is(f.result.start.at..f.result.end.at).next().map_or(f.range.start.at, |s| s.1);
                out.extend(text.chars().map(|c| (c, look)));
                at = f.range.end.at;
                if out.len() > LONGEST {
                    return None;
                }
            } else if f.result.start.para == p.id {
                code_to = f.result.start.at;
            }
        }
        out.extend(as_it_is(at..to.at));
        (out.len() <= LONGEST).then_some(out)
    }

    /// The nearest text in a style, above a paragraph or else below it.
    fn styled(&self, name: &str, from: usize) -> Option<Range<Pos>> {
        let ids = self.styles(name);
        let is =
            |i: &usize| !self.boxes.contains_key(i) && ids.contains(&*self.formats.style_of(&self.paras[*i].props));
        let near = (0..=from).rev().find(is).or_else(|| (from + 1..self.body).find(is))?;
        let p = &self.paras[near];
        Some(Pos { para: p.id, at: 0 }..Pos { para: p.id, at: p.len() })
    }

    /// The number that captions of a kind have come to at a place.
    pub(crate) fn reached(&self, kind: &str, at: Place) -> i32 {
        let all = self.kinds.get(&key(kind)).map_or(&[][..], Vec::as_slice);
        all.iter().rev().find(|(p, _)| *p <= at).map_or(0, |n| n.1)
    }

    /// The label of a paragraph in a list.
    pub(crate) fn label(&self, place: usize) -> Option<&Label> {
        self.lists.at.get(&place).map(|n| &self.lists.numbered[*n].label)
    }

    /// The paragraphs of the text.
    pub(crate) fn body(&self) -> &[Arc<Para>] {
        &self.paras[..self.body]
    }

    /// What a bookmark is about.
    pub(crate) fn marked(&self, name: &str) -> Option<Range<Pos>> {
        self.all_marks().get(&name.to_lowercase()).map(|m| m.range.clone())
    }

    pub(crate) fn marks(&self) -> impl Iterator<Item = &Bookmark> {
        self.all_marks().values()
    }

    /// The bookmarks by their names in small letters. Most documents have no use for them.
    fn all_marks(&self) -> &HashMap<String, Bookmark> {
        self.marks.get_or_init(|| {
            let in_boxes: Vec<Block> = self.boxes.keys().map(|n| Block::Para(self.paras[*n].clone())).collect();
            let all = self.snap.stories.iter().flat_map(|s| bookmarks(&s.blocks)).chain(bookmarks(&in_boxes));
            let mut out = HashMap::new();
            for (name, mark) in all {
                out.entry(name).or_insert(mark);
            }
            out
        })
    }

    /// The page of a place as that shows its number.
    pub fn page_of(&self, to: Pos) -> Option<String> {
        let page = self.page_at(to)?;
        Some(format!("{}{}", page.chapter, Code::default().number(page.number, &page.format)))
    }

    pub(crate) fn para(&self, id: NodeId) -> Option<&Arc<Para>> {
        Some(&self.paras[*self.order.get(&id)?])
    }

    /// The ids of the styles that go by a name. A number is that of a heading.
    pub(crate) fn styles(&self, name: &str) -> Rc<HashSet<String>> {
        if let Some(known) = self.named.borrow().get(name) {
            return known.clone();
        }
        let ids = Rc::new(self.find_styles(name));
        self.named.borrow_mut().insert(name.into(), ids.clone());
        ids
    }

    fn find_styles(&self, name: &str) -> HashSet<String> {
        let name = match name.parse::<usize>() {
            Ok(n) => format!("heading {n}"),
            Err(_) => name.to_lowercase(),
        };
        let names: Vec<&str> = name.split(',').map(str::trim).collect();
        let (mut out, mut local) = (HashSet::new(), HashSet::new());
        for key in self.snap.styles.keys() {
            let Some(e) = key.strip_prefix("style:").and_then(|_| self.snap.styles.get(key)) else { continue };
            let text = |n: &str| e.get(n).and_then(El::val).unwrap_or_default().to_lowercase();
            let (own, others) = (text("w:name"), text("w:aliases"));
            let id = e.attr("w:styleId").unwrap_or_default();
            if names.iter().any(|n| *n == own || others.split(',').any(|o| o.trim() == *n)) {
                out.insert(id.to_string());
            }
            local.extend(names.iter().any(|n| local_id(n).eq_ignore_ascii_case(id)).then(|| id.to_string()));
        }
        if out.is_empty() { local } else { out }
    }

    /// The number that a field of a sequence gets when it comes in at a place, with other codes for those before it.
    pub(crate) fn counted(&self, codes: impl Fn(usize, &Code) -> Code, own: &Code, at: Place) -> i32 {
        let mut last = Counts { headings: self.headings(), kinds: HashMap::new() };
        for (n, code) in self.codes.iter().enumerate().filter(|(_, c)| c.name == "SEQ") {
            let place = self.place(self.fields[n].range.start);
            if place >= at {
                break;
            }
            last.next(&codes(n, code), place);
        }
        last.next(own, at).unwrap_or(1)
    }

    /// The number of a chapter as a field would show it at a place.
    pub(crate) fn chapter(&self, code: &Code, at: Place) -> Option<String> {
        let there = self.styled(code.arg()?, at.0)?;
        let lists = Lists::new(self.formats, self.snap.body(), &self.order);
        Some(lists.number(self.place(there.start).0, at.0, Way::Own, true, ""))
    }

    /// The numbers of the captions and the like, by their place among the fields.
    #[allow(clippy::type_complexity)]
    fn count(&self) -> (HashMap<usize, i32>, HashMap<String, Vec<(Place, i32)>>) {
        let mut out = HashMap::new();
        if !self.codes.iter().any(|c| c.name == "SEQ") {
            return Default::default();
        }
        let mut last = Counts { headings: self.headings(), kinds: HashMap::new() };
        for (n, code) in self.codes.iter().enumerate().filter(|(_, c)| c.name == "SEQ") {
            let place = self.place(self.fields[n].range.start);
            // Headers and notes have no numbers of this kind.
            if place.0 >= self.body {
                break;
            }
            out.extend(last.next(code, place).map(|v| (n, v)));
        }
        // One that names a place shows the number there.
        for (n, code) in self.codes.iter().enumerate().filter(|(_, c)| c.name == "SEQ" && c.args.len() > 1) {
            let there = self.marked(&code.args[1]).map(|r| self.place(r.end));
            let kind = last.kinds.get(&key(&code.args[0]));
            let found = there.zip(kind).and_then(|(t, k)| k.iter().rev().find(|(p, _)| *p < t));
            out.extend(found.map(|(_, v)| (n, *v)));
        }
        (out, last.kinds)
    }

    /// The paragraphs that begin a chapter or a part of one, and on which level.
    fn headings(&self) -> Vec<(usize, i32)> {
        let mut known = HashMap::new();
        let mut level = |p: &Para| {
            let style = self.formats.style_of(&p.props);
            let level = |s: &Arc<str>| heading_level(&self.formats.info(s)?.name);
            *known.entry(style).or_insert_with_key(level)
        };
        self.unboxed().filter_map(|(i, p)| Some((i, level(p)? as i32 + 1))).collect()
    }
}

/// What Word makes of the name of a style in the language of its menus, such as Ttulo1 of Título 1.
fn local_id(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect()
}

fn beside(above: bool) -> &'static str {
    if above { "above" } else { "below" }
}

/// The numbers of captions so far.
struct Counts {
    headings: Vec<(usize, i32)>,
    /// The numbers of each kind, and where they are.
    kinds: HashMap<String, Vec<(Place, i32)>>,
}

impl Counts {
    fn next(&mut self, code: &Code, at: Place) -> Option<i32> {
        if code.args.len() > 1 {
            return None;
        }
        let kind = self.kinds.entry(key(code.arg()?)).or_default();
        let (before, value) = kind.last().copied().unwrap_or_default();
        let number = |s: char| code.after(s).and_then(|v| v.parse::<i32>().ok());
        let new_part = number('s').is_some_and(|level| {
            let from = self.headings.partition_point(|(i, _)| *i <= before.0);
            self.headings[from..].iter().take_while(|(i, _)| *i <= at.0).any(|(_, l)| *l <= level)
        });
        let next = match number('r') {
            Some(r) => r,
            None if code.has('c') => value,
            None if new_part => 1,
            None => value.saturating_add(1),
        };
        kind.push((at, next));
        Some(next)
    }
}

/// The numbers of the paragraphs, each with the paragraphs above that it belongs to.
#[derive(Default)]
struct Lists {
    numbered: Vec<Numbered>,
    /// Which of them a paragraph is, by its place.
    at: HashMap<usize, usize>,
    /// Those of each list.
    lists: HashMap<String, Vec<usize>>,
}

struct Numbered {
    place: usize,
    list: String,
    label: Label,
    /// Without words.
    bare: String,
    /// The highest level that the label tells the number of.
    tells: usize,
    /// The nearest one on a higher level.
    above: Option<usize>,
}

impl Lists {
    fn new(formats: &Formats, story: &Story, order: &IdMap<usize>) -> Self {
        let mut out = Lists::default();
        formats.number(story, |p, label, (counters, num)| {
            let (bare, tells) = counters.bare(num, label.level);
            let list = formats.list(num).unwrap_or_default().to_string();
            let same = out.lists.entry(list.clone()).or_default();
            let mut above = same.last().copied();
            while let Some(a) = above.filter(|a| out.numbered[*a].label.level >= label.level) {
                above = out.numbered[a].above;
            }
            same.push(out.numbered.len());
            out.at.insert(order[&p.id], out.numbered.len());
            out.numbered.push(Numbered { place: order[&p.id], list, label, bare, tells, above });
        });
        out
    }

    /// The number of a paragraph as it is told in another one, with `between` where the numbers of two
    /// paragraphs meet.
    fn number(&self, of: usize, from: usize, way: Way, bare: bool, between: &str) -> String {
        let Some(&of) = self.at.get(&of) else { return "0".into() };
        let mut parts = vec![of];
        if way != Way::Own {
            let near = if way == Way::Near { self.shared(of, from) } else { HashSet::new() };
            let mut tells = self.numbered[of].tells;
            let mut above = self.numbered[of].above;
            while let Some(a) = above.filter(|a| !near.contains(a)) {
                let n = &self.numbered[a];
                if n.label.level < tells {
                    parts.push(a);
                    tells = n.tells;
                }
                above = n.above;
            }
        }
        let text = |n: usize| if bare { &self.numbered[n].bare } else { &self.numbered[n].label.text };
        let mut out = String::new();
        for part in parts.into_iter().rev().map(text) {
            // A full stop at the end is only there to part two numbers.
            if out.ends_with('.') && !part.starts_with(char::is_alphanumeric) {
                out.pop();
            }
            if !out.is_empty() {
                out += between;
            }
            out += part;
        }
        if out.ends_with('.') {
            out.pop();
        }
        if out.is_empty() { "0".into() } else { out }
    }

    /// The paragraphs that a number and the text in another place both belong to.
    fn shared(&self, of: usize, from: usize) -> HashSet<usize> {
        let up = |n: usize| std::iter::successors(Some(n), |n| self.numbered[*n].above);
        let same = &self.lists[&self.numbered[of].list];
        let last = same.partition_point(|n| self.numbered[*n].place <= from).checked_sub(1);
        let here: HashSet<usize> = last.into_iter().flat_map(|l| up(same[l])).collect();
        up(of).skip(1).filter(|n| here.contains(n)).collect()
    }
}

/// The paragraphs of the text with those in its boxes, each of these beside the one that its box belongs to.
/// Boxes without fields and bookmarks are left out, unless `all` are wanted.
fn with_boxes(story: &Story, all: bool) -> (Vec<Arc<Para>>, BTreeMap<usize, Host>) {
    let (mut out, mut boxes) = (Vec::new(), BTreeMap::new());
    let mut objects = 0;
    let mut add = |out: &mut Vec<Arc<Para>>, p: &Para, at: usize, o: &Obj| {
        objects += 1;
        for (nth, b) in o.boxed(objects).into_iter().enumerate() {
            boxes.insert(out.len(), Host { at: Pos { para: p.id, at }, nth });
            out.push(Arc::new(b));
        }
    };
    let wanted = |o: &&Obj| match all {
        true => o.has_boxes(),
        false => o.has_boxes_with("<w:fld") || o.has_boxes_with("<w:bookmarkStart"),
    };
    for p in story.paras() {
        let held: Vec<(usize, &Obj)> =
            p.spans().filter_map(|(at, r)| Some((at, r.obj.as_ref().filter(wanted)?))).collect();
        // What a paragraph says itself comes after the boxes at its start.
        let first = p.spans().find(|(_, r)| r.obj.as_ref().is_none_or(|o| o.mark().is_some())).map_or(0, |s| s.0);
        let (before, after): (Vec<_>, Vec<_>) = held.into_iter().partition(|(at, _)| *at < first);
        before.into_iter().for_each(|(at, o)| add(&mut out, p, at, o));
        out.push(p.clone());
        after.into_iter().for_each(|(at, o)| add(&mut out, p, at, o));
    }
    (out, boxes)
}
