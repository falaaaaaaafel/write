//! Text in boxes, which lies inside a stored object. It can be read and brought up to date, but not edited.
use crate::{
    model::{NodeId, Obj, ObjKind, Para, Props, Run},
    store::{Item, items_of, read_items, read_props, write_para},
    xml::{El, Parsed, parse_fragment},
};
use std::ops::Range;

/// The boxes of an object: their source and their paragraphs, once for new programs and once more for old ones.
struct Boxes {
    src: Parsed,
    new: Vec<Range<usize>>,
    old: Vec<Range<usize>>,
}

impl Obj {
    pub fn has_boxes(&self) -> bool {
        self.kind == ObjKind::InRun && self.xml.contains("<w:txbxContent")
    }

    /// Whether it has boxes, and in these some XML.
    pub(crate) fn has_boxes_with(&self, part: &str) -> bool {
        self.has_boxes() && self.xml.contains(part)
    }

    fn boxes(&self) -> Option<Boxes> {
        let root = self.has_boxes().then(|| parse_fragment(&self.xml).ok())??;
        let (mut new, mut old) = (Vec::new(), Vec::new());
        each(&root, false, false, &mut |p, for_old| if for_old { &mut old } else { &mut new }.push(p.range.clone()));
        // A file for old programs only.
        if new.is_empty() {
            new = std::mem::take(&mut old);
        }
        Some(Boxes { src: Parsed { root, source: self.xml.to_string().into() }, new, old })
    }

    /// The paragraphs in its boxes. `nth` keeps their ids apart from those of other objects.
    pub(crate) fn boxed(&self, nth: usize) -> Vec<Para> {
        let Some(b) = self.boxes() else { return Vec::new() };
        let id = |n: usize| NodeId((1 << 62) | (nth as u64) << 24 | n as u64);
        b.new.iter().enumerate().filter_map(|(n, r)| read(b.src.slice(r), id(n))).collect()
    }

    /// Its XML with something changed in one of the paragraphs in its boxes.
    pub(crate) fn with_change(&self, nth: usize, f: impl FnOnce(Para) -> Para) -> Option<String> {
        self.with_boxed(&[(nth, f(self.boxed(0).into_iter().nth(nth)?))])
    }

    /// Its XML with other paragraphs in its boxes, by their places among those of [`Self::boxed`].
    pub(crate) fn with_boxed(&self, paras: &[(usize, Para)]) -> Option<String> {
        let b = self.boxes()?;
        let mut places: Vec<(Range<usize>, &Para)> = Vec::new();
        for (n, p) in paras {
            places.push((b.new.get(*n)?.clone(), p));
            places.extend((b.old.len() == b.new.len()).then(|| (b.old[*n].clone(), p)));
        }
        places.sort_by_key(|(r, _)| r.start);
        let mut out = self.xml.to_string();
        for (r, p) in places.into_iter().rev() {
            let mut xml = String::new();
            write_para(p, &mut xml);
            out.replace_range(r, &xml);
        }
        Some(out)
    }
}

fn each(e: &El, inside: bool, old: bool, see: &mut impl FnMut(&El, bool)) {
    match e.name.as_str() {
        "w:p" if inside => see(e, old),
        name => e.els().for_each(|k| each(k, inside || name == "w:txbxContent", old || name == "mc:Fallback", see)),
    }
}

/// A paragraph that is in no document yet.
pub(crate) fn read_para(xml: &str) -> Option<Para> {
    read(xml, NodeId::NONE)
}

fn read(xml: &str, id: NodeId) -> Option<Para> {
    let src = Parsed { root: parse_fragment(xml).ok()?, source: xml.into() };
    let e = &src.root;
    let mut open = String::new();
    e.write_open(&mut open);
    let attrs = open[e.name.len() + 1..open.len() - 1].to_string();
    let props = e.get("w:pPr").map_or_else(Props::default, |p| read_props(p, &src));
    Some(Para { id, attrs, props, text: String::new(), runs: vec![] }.with(read_items(e, &src)))
}

impl Para {
    /// The same paragraph with other content.
    pub(crate) fn with(mut self, items: Vec<Item>) -> Para {
        (self.text, self.runs) = (String::new(), Vec::new());
        for i in items {
            self.text.push(i.ch);
            match self.runs.last_mut() {
                Some(r) if r.obj.is_none() && i.obj.is_none() && r.props == i.props => r.len += 1,
                _ => self.runs.push(Run { len: 1, props: i.props, obj: i.obj }),
            }
        }
        self
    }

    /// The same paragraph with other letters in a part of it, where all that is no letter stays. They stand where the
    /// first one was, and get the properties of that.
    pub(crate) fn with_letters(self, range: Range<usize>, new: impl FnOnce(&Props) -> Vec<Item>) -> Para {
        let seen: Vec<usize> = self.seen_in(range.clone()).iter().map(|s| s.0).collect();
        let first = seen.first().copied();
        let at = first.or(range.start.checked_sub(1)).and_then(|at| self.run_at(at));
        let new = new(&at.map(|r| r.props.clone()).unwrap_or_default());
        let mut items = items_of(&self, 0);
        for at in seen.iter().rev() {
            items.remove(*at);
        }
        let at = first.unwrap_or(range.start);
        items.splice(at..at, new);
        self.with(items)
    }

    /// The same paragraph with other items in a part of it.
    pub(crate) fn spliced(self, range: Range<usize>, new: impl IntoIterator<Item = Item>) -> Para {
        let mut items = items_of(&self, 0);
        items.splice(range, new);
        self.with(items)
    }
}
