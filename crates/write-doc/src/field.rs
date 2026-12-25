//! Fields and links: text that leads somewhere, or that Word works out itself.
use crate::{
    Pos, Snapshot,
    code::Code,
    model::{Block, NodeId, Obj, ObjKind, Para, Props, Story},
    store::Item,
    xml::{El, parse_fragment},
};
use std::{collections::HashMap, ops::Range, sync::Arc};

/// A field, such as a page number. Its places are those in one paragraph, or in a whole story for one that
/// goes over several, such as a table of contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field<P = usize> {
    /// All that belongs to it, and the part that shows.
    pub range: Range<P>,
    pub result: Range<P>,
    /// What Word is told to do.
    pub code: String,
    /// Whether its result has to stay as it is.
    pub locked: bool,
}

impl<P> Field<P> {
    /// The parts of the code.
    pub fn parts(&self) -> Code {
        Code::read(&self.code)
    }

    /// Its name in capitals, such as `PAGE`.
    pub fn name(&self) -> String {
        self.code.split_whitespace().next().unwrap_or("").to_uppercase()
    }
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTo {
    /// A page on the web, another file, or someone's address.
    Address(String),
    /// A named place in the same document.
    Bookmark(String),
}

impl LinkTo {
    /// Whether this is how the lines of a table of contents lead to their headings. Word shows these as plain text on
    /// the page, although they have the style of a link.
    pub fn is_of_contents(&self) -> bool {
        matches!(self, LinkTo::Bookmark(b) if b.starts_with("_Toc"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub range: Range<usize>,
    pub to: LinkTo,
}

impl Para {
    /// The fields that are all in it. One inside another comes first.
    pub fn fields(&self) -> Vec<Field> {
        self.read_fields().0
    }

    /// The same with those that begin in it and show their result, but end in a later paragraph. Of these it
    /// is the part in this one.
    pub fn fields_begun(&self) -> Vec<Field> {
        let (mut out, open) = self.read_fields();
        let end = self.len();
        out.extend(open.into_iter().rev().filter(|o| o.result.is_some()).map(|o| o.ends(end, end)));
        out
    }

    /// Where it goes on by itself: behind the ends of fields from paragraphs above it that stand before its text.
    pub fn own_start(&self) -> usize {
        let objects = self.spans().map_while(|(at, r)| Some((at, r.obj.as_ref()?.mark())));
        let before = objects.take_while(|(_, m)| matches!(m, None | Some(Mark::End | Mark::SimpleEnd)));
        before.filter(|(_, m)| m.is_some()).last().map_or(0, |(at, _)| at + 1)
    }

    fn read_fields(&self) -> (Vec<Field>, Vec<Open<usize>>) {
        let (mut done, mut open) = (Vec::new(), Vec::new());
        self.pass_fields(&mut open, |at| at, &mut done);
        (done, open)
    }

    /// Goes on with the fields that are open where it begins. `pos` makes a place of one in this paragraph.
    pub(crate) fn pass_fields<P: Copy>(
        &self,
        open: &mut Vec<Open<P>>,
        pos: impl Fn(usize) -> P,
        done: &mut Vec<Field<P>>,
    ) {
        for (at, r) in self.spans() {
            match &r.obj {
                Some(o) => done.extend(pass(open, o, pos(at), pos(at + r.len))),
                None if open.iter().any(|f| f.result.is_none()) => {
                    add_code(open, &self.text.chars().skip(at).take(r.len).collect::<String>());
                }
                None => {}
            }
        }
    }
}

impl Story {
    /// All fields that end in it. One inside another comes first.
    pub fn fields(&self) -> Vec<Field<Pos>> {
        let (mut done, mut open) = (Vec::new(), Vec::new());
        let mut read = |p: &Arc<Para>| p.pass_fields(&mut open, |at| Pos { para: p.id, at }, &mut done);
        self.blocks.iter().for_each(|b| b.each_para(&mut read));
        done
    }

    /// Whether a place is in a field, or in one that goes on from there without an end. This does not read
    /// what comes after the place.
    pub(crate) fn has_field_at(&self, pos: Pos) -> bool {
        let mut open: Vec<Open<usize>> = Vec::new();
        let mut read = |p: &Arc<Para>| {
            let here = p.id == pos.para;
            let marks = p.spans().filter_map(|(at, r)| r.obj.as_ref().map(|o| (at, o)));
            for (at, o) in marks.take_while(|(at, _)| !here || *at < pos.at) {
                pass(&mut open, o, at, at + 1);
            }
            here.then_some(!open.is_empty())
        };
        self.blocks.iter().find_map(|b| b.find_para(&mut read)).unwrap_or(false)
    }
}

/// A mark of a field, such as that of its `end`.
pub(crate) fn mark(kind: &str) -> El {
    El::new("w:fldChar").with("w:fldCharType", kind)
}

impl Field {
    /// A field in a paragraph, by its places in the document.
    pub(crate) fn of_para(self, para: NodeId) -> Field<Pos> {
        let place = |r: Range<usize>| Pos { para, at: r.start }..Pos { para, at: r.end };
        Field { range: place(self.range), result: place(self.result), code: self.code, locked: self.locked }
    }
}

impl Field<Pos> {
    /// The same field, by its places in the paragraph that it is in.
    pub(crate) fn within(&self) -> Field {
        Field {
            range: self.range.start.at..self.range.end.at,
            result: self.result.start.at..self.result.end.at,
            code: self.code.clone(),
            locked: self.locked,
        }
    }

    /// The part of the field that is in the paragraph where it begins, which has so many letters.
    pub(crate) fn first_part(&self, len: usize) -> Field {
        let head = self.range.start.para;
        let end = |pos: Pos| if pos.para == head { pos.at } else { len };
        Field {
            range: self.range.start.at..end(self.range.end),
            result: end(self.result.start)..end(self.result.end),
            code: self.code.clone(),
            locked: self.locked,
        }
    }
}

/// The code of a field as Word writes it. A tab stands by itself, as one inside the text of a file is a mere blank.
pub(crate) fn code_items(code: &str, look: &Props) -> Vec<Item> {
    let mut out = Vec::new();
    for (n, part) in code.split('\t').enumerate() {
        out.extend((n > 0).then(|| Item::letter('\t', look)));
        let text = El::new("w:instrText").with("xml:space", "preserve").text_child(part);
        out.extend((!part.is_empty()).then(|| Item::object(ObjKind::InRun, &text.to_string(), look)));
    }
    out
}

/// A field as Word writes it. `look` is that of its marks, and `shown` that of its result.
pub(crate) fn field_items(code: &str, result: &str, look: &Props, shown: &Props) -> Vec<Item> {
    let part = |e: El| Item::object(ObjKind::InRun, &e.to_string(), look);
    let mut out = vec![part(mark("begin"))];
    out.extend(code_items(&format!(" {code} "), look));
    out.push(part(mark("separate")));
    out.extend(result.chars().map(|c| Item::letter(c, shown)));
    out.push(part(mark("end")));
    out
}

/// What an object is for the field around it.
pub(crate) enum Mark {
    Begin {
        locked: bool,
    },
    /// A field that has its whole code in one place, and its result between here and its end, if it has any.
    Simple {
        code: String,
        locked: bool,
        ends: bool,
    },
    Code(String),
    Result,
    End,
    SimpleEnd,
}

impl Obj {
    /// How much deeper in links, fields and the like the text after it is than the text before.
    pub fn nests(&self) -> i32 {
        match self.kind {
            ObjKind::Open => 1,
            ObjKind::Close => -1,
            _ if self.name() != "w:fldChar" => 0,
            _ => match self.mark() {
                Some(Mark::Begin { .. }) => 1,
                Some(Mark::End) => -1,
                _ => 0,
            },
        }
    }

    /// The mark that it is, if it is written as most are. That is told from its text alone, as a document can have
    /// thousands of them.
    fn usual_mark(&self) -> Option<Mark> {
        match &*self.xml {
            r#"<w:fldChar w:fldCharType="begin"/>"# => return Some(Mark::Begin { locked: false }),
            r#"<w:fldChar w:fldCharType="separate"/>"# => return Some(Mark::Result),
            r#"<w:fldChar w:fldCharType="end"/>"# => return Some(Mark::End),
            _ => {}
        }
        let (head, text) = self.xml.strip_suffix("</w:instrText>")?.split_once('>')?;
        let usual = matches!(head, "<w:instrText" | r#"<w:instrText xml:space="preserve""#);
        let plain = usual && !text.contains(['<', '\r']);
        plain.then(|| quick_xml::escape::unescape(text).ok().map(|t| Mark::Code(t.into_owned())))?
    }

    pub(crate) fn mark(&self) -> Option<Mark> {
        if let Some(usual) = self.usual_mark() {
            return Some(usual);
        }
        let locked = |e: &El| e.attr("w:fldLock").is_some_and(|v| matches!(v, "1" | "true" | "on"));
        match (self.name(), self.kind) {
            ("w:fldChar", _) => {
                let e = self.el()?;
                match e.attr("w:fldCharType")? {
                    "begin" => Some(Mark::Begin { locked: locked(&e) }),
                    "separate" => Some(Mark::Result),
                    "end" => Some(Mark::End),
                    _ => None,
                }
            }
            ("w:instrText", _) => Some(Mark::Code(self.el()?.text())),
            ("w:fldSimple", ObjKind::Close) => Some(Mark::SimpleEnd),
            ("w:fldSimple", kind) => {
                let e = self.el()?;
                let code = e.attr("w:instr").unwrap_or_default().into();
                Some(Mark::Simple { code, locked: locked(&e), ends: kind != ObjKind::Open })
            }
            _ => None,
        }
    }
}

/// A field whose end is still to come.
pub(crate) struct Open<P> {
    from: P,
    /// Where its result begins, once that is known.
    result: Option<P>,
    code: String,
    locked: bool,
    simple: bool,
}

impl<P: Copy> Open<P> {
    /// `at` is where the mark of its end is, and `after` what follows that.
    fn ends(self, at: P, after: P) -> Field<P> {
        Field { range: self.from..after, result: self.result.unwrap_or(at)..at, code: self.code, locked: self.locked }
    }
}

/// Some text belongs to the code that it stands in. So does what another field in the code shows.
fn add_code<P>(open: &mut [Open<P>], text: &str) {
    if let Some(f) = open.iter_mut().rev().find(|f| f.result.is_none()) {
        f.code.push_str(text);
    }
}

/// Goes past an object that stands at `at`, with `after` behind it. Returns the field that ends with it.
pub(crate) fn pass<P: Copy>(open: &mut Vec<Open<P>>, o: &Obj, at: P, after: P) -> Option<Field<P>> {
    match o.mark() {
        Some(Mark::Begin { locked }) => {
            open.push(Open { from: at, result: None, code: String::new(), locked, simple: false });
            None
        }
        // There is no place in it for a result. It shows where the field stands.
        Some(Mark::Simple { code, locked, ends: true }) => {
            Some(Field { range: at..after, result: at..at, code, locked })
        }
        Some(Mark::Simple { code, locked, .. }) => {
            open.push(Open { from: at, result: Some(after), code, locked, simple: true });
            None
        }
        Some(Mark::Code(text)) => {
            add_code(open, &text);
            None
        }
        Some(Mark::Result) => {
            open.last_mut()?.result.get_or_insert(after);
            None
        }
        // Neither kind can end the other. What is still open in a simple field ends nowhere.
        Some(Mark::End) => open.pop_if(|f| !f.simple).map(|f| f.ends(at, after)),
        Some(Mark::SimpleEnd) => {
            open.truncate(open.iter().rposition(|f| f.simple)? + 1);
            open.pop().map(|f| f.ends(at, after))
        }
        None => {
            if o.name() == "w:noBreakHyphen" {
                add_code(open, "-");
            }
            None
        }
    }
}

impl Snapshot {
    /// The links in a paragraph of a part, in their order. Of one inside another the outer one counts.
    pub fn links(&self, part: &str, p: &Para) -> Vec<Link> {
        let mut out: Vec<Link> = Vec::new();
        let mut open: Vec<Option<(usize, LinkTo)>> = Vec::new();
        for (at, r) in p.spans() {
            let Some(o) = &r.obj else { continue };
            match o.kind {
                ObjKind::Open => {
                    let el = (o.name() == "w:hyperlink").then(|| o.el()).flatten();
                    let to = el.and_then(|e| {
                        let place = e.attr("w:anchor").filter(|a| !a.is_empty());
                        let rel = e.attr("r:id").and_then(|id| self.rel(part, id));
                        match (rel, place) {
                            (Some(r), Some(a)) if !r.target.contains('#') => address(&format!("{}#{a}", r.target)),
                            (Some(r), _) => address(&r.target),
                            (None, a) => a.map(|a| LinkTo::Bookmark(a.into())),
                        }
                    });
                    open.push(to.map(|to| (at + r.len, to)));
                }
                ObjKind::Close => {
                    out.extend(open.pop().flatten().map(|(from, to)| Link { range: from..at, to }));
                }
                _ => {}
            }
        }
        out.extend(p.fields().into_iter().filter_map(|f| Some(Link { to: leads(&f)?, range: f.result })));
        out.retain(|l| !l.range.is_empty());
        out.sort_by_key(|l| (l.range.start, usize::MAX - l.range.end));
        let mut end = 0;
        out.retain(|l| {
            let outer = l.range.start >= end;
            end = end.max(l.range.end);
            outer
        });
        out
    }
}

fn address(to: &str) -> Option<LinkTo> {
    match to.trim() {
        "" => None,
        t => Some(t.strip_prefix('#').map_or_else(|| LinkTo::Address(t.into()), |b| LinkTo::Bookmark(b.into()))),
    }
}

/// Where a click on a field leads.
pub fn leads(f: &Field) -> Option<LinkTo> {
    if !matches!(f.name().as_str(), "HYPERLINK" | "REF" | "PAGEREF" | "NOTEREF") {
        return None;
    }
    let code = f.parts();
    let (to, place) = (code.arg().filter(|a| !a.is_empty()), code.after('l').filter(|p| !p.is_empty()));
    match (code.name.as_str(), to, place) {
        ("HYPERLINK", Some(a), Some(p)) => address(&format!("{a}#{p}")),
        ("HYPERLINK", Some(a), None) => address(a),
        ("HYPERLINK", None, p) => p.map(|p| LinkTo::Bookmark(p.into())),
        (_, Some(b), _) if code.has('h') => Some(LinkTo::Bookmark(b.into())),
        _ => None,
    }
}

/// A name for a part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub name: String,
    pub range: Range<Pos>,
}

/// The bookmarks in some text, by their names in small letters, as Word does not tell capitals apart.
pub fn bookmarks(blocks: &[Block]) -> HashMap<String, Bookmark> {
    let mut found = Found::default();
    blocks.iter().for_each(|b| found.look(b));
    // One that ends nowhere goes on to the end.
    for o in std::mem::take(&mut found.open) {
        if let (Some(from), Some(end)) = (o.from, found.last) {
            found.keep(o.name, from..end);
        }
    }
    found.done
}

/// The bookmarks that were found so far.
#[derive(Default)]
struct Found {
    done: HashMap<String, Bookmark>,
    open: Vec<Begun>,
    /// The end of the last paragraph.
    last: Option<Pos>,
}

/// A bookmark that was not told to the end yet.
struct Begun {
    id: String,
    name: String,
    /// Where it begins. Between paragraphs that is at the start of the next one.
    from: Option<Pos>,
    ended: bool,
}

impl Found {
    fn keep(&mut self, name: String, range: Range<Pos>) {
        self.done.entry(name.to_lowercase()).or_insert(Bookmark { name, range });
    }

    fn look(&mut self, b: &Block) {
        match b {
            Block::Para(p) => {
                let pos = |at| Pos { para: p.id, at };
                for mut o in std::mem::take(&mut self.open) {
                    let from = *o.from.get_or_insert(pos(0));
                    match o.ended {
                        true => self.keep(o.name, from..from),
                        false => self.open.push(o),
                    }
                }
                for (at, r) in p.spans() {
                    if let Some(o) = &r.obj {
                        self.mark(&o.xml, Some(pos(at)));
                    }
                }
                self.last = Some(pos(p.len()));
            }
            Block::Group(g) => g.kids.iter().for_each(|k| self.look(k)),
            Block::Raw(r) | Block::Section(r) => self.mark(&r.xml, None),
        }
    }

    /// `at` is where the mark stands, unless that is between paragraphs.
    fn mark(&mut self, xml: &str, at: Option<Pos>) {
        let Some(e) = xml.starts_with("<w:bookmark").then(|| parse_fragment(xml).ok()).flatten() else { return };
        let id = e.attr("w:id").unwrap_or_default();
        match e.attr("w:name").filter(|_| e.name == "w:bookmarkStart") {
            Some(name) => {
                self.open.push(Begun { id: id.into(), name: name.into(), from: at, ended: false });
            }
            None => {
                let Some(n) = self.open.iter().position(|o| o.id == id && !o.ended) else { return };
                match (self.open[n].from, at.or(self.last)) {
                    (Some(from), Some(end)) => {
                        let name = self.open.remove(n).name;
                        self.keep(name, from..end);
                    }
                    _ => self.open[n].ended = true,
                }
            }
        }
    }
}
