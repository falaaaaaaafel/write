//! Ways through a file: bookmarks for its headings, and links.
use crate::{Source, says::Says};
use krilla::{
    action::{Action, LinkAction},
    annotation::{Annotation, LinkAnnotation, Target},
    destination::XyzDestination,
    geom::{Point, Quadrilateral, Rect as Area},
    outline::{Outline, OutlineNode},
};
use std::{collections::HashMap, ops::Range, rc::Rc};
use write_doc::{
    Pos, TOP,
    field::{Link, LinkTo, bookmarks},
    model::{Block, IdMap, Para},
};
use write_layout::{
    line::ParaBox,
    object::{Rect, TextBox},
};

/// Knows where things are in the file.
pub struct Places<'a> {
    source: &'a Source<'a>,
    pages: Range<usize>,
    bookmarks: HashMap<String, Pos>,
    /// The part that says where the links of a paragraph lead, unless that is the main text.
    homes: IdMap<&'a str>,
    links: IdMap<Rc<Vec<Link>>>,
}

impl<'a> Places<'a> {
    pub fn new(source: &'a Source<'a>, pages: Range<usize>) -> Self {
        let mut out =
            Places { source, pages, bookmarks: HashMap::new(), homes: IdMap::default(), links: IdMap::default() };
        let stories = source.snapshot.stories.iter();
        let mut waiting: Vec<_> = stories.flat_map(|s| out.learn(&s.blocks, &s.part)).collect();
        // Shapes come last. If a name is there twice, the one in the text counts.
        while !waiting.is_empty() {
            waiting = waiting.into_iter().flat_map(|b| out.learn(&b.blocks, &b.part)).collect();
        }
        out
    }

    /// Finds out about the text in a part, and gives what is in the shapes there.
    fn learn(&mut self, blocks: &'a [Block], part: &'a str) -> Vec<&'a TextBox> {
        for (name, mark) in bookmarks(blocks) {
            self.bookmarks.entry(name).or_insert(mark.range.start);
        }
        let mut boxes = vec![];
        let mut paras = vec![];
        blocks.iter().for_each(|b| b.each_para(&mut |p| paras.push(p)));
        for p in paras {
            if part != self.source.snapshot.body().part {
                self.homes.insert(p.id, part);
            }
            let drawings = self.source.layout.shown(p.id).into_iter().flat_map(|s| s.shaped.drawings());
            boxes.extend(drawings.flat_map(|(_, d)| d.art.boxes()));
        }
        boxes
    }

    /// Just above a character, unless its page is not in the file.
    fn to(&self, Pos { para, at }: Pos) -> Option<XyzDestination> {
        let place = self.source.layout.caret(para, at, false, 0).filter(|c| self.pages.contains(&c.page))?;
        Some(XyzDestination::new(place.page - self.pages.start, Point::from_xy(0.0, (place.top - 4.0).max(0.0))))
    }

    /// The links in a paragraph that lead somewhere.
    pub fn links(&mut self, p: &Para) -> Rc<Vec<Link>> {
        if let Some(l) = self.links.get(&p.id) {
            return l.clone();
        }
        let snap = self.source.snapshot;
        let part = self.homes.get(&p.id).copied().unwrap_or(&snap.body().part);
        let mut all = snap.links(part, p);
        all.retain(|l| self.target(&l.to).is_some());
        let all = Rc::new(all);
        self.links.insert(p.id, all.clone());
        all
    }

    fn target(&self, to: &LinkTo) -> Option<Target> {
        match to {
            LinkTo::Address(a) => Some(Target::Action(Action::Link(LinkAction::new(plain(a))))),
            LinkTo::Bookmark(b) => {
                let to = match self.bookmarks.get(&b.to_lowercase()) {
                    Some(pos) => self.to(*pos)?,
                    // The top of the document has a name without a bookmark.
                    None if b.eq_ignore_ascii_case(TOP) && self.pages.contains(&0) => {
                        XyzDestination::new(0, Point::from_xy(0.0, 0.0))
                    }
                    None => return None,
                };
                Some(Target::Destination(to.into()))
            }
        }
    }

    /// A link over some areas of a page. `text` is what is there.
    pub fn link(&self, to: &LinkTo, areas: &[Rect], text: &str) -> Option<Annotation> {
        let areas: Vec<Quadrilateral> =
            areas.iter().filter_map(|r| Some(Area::from_xywh(r.x, r.y, r.w, r.h)?.into())).collect();
        if areas.is_empty() {
            return None;
        }
        let said = match to {
            LinkTo::Address(a) => a.clone(),
            LinkTo::Bookmark(_) => text.trim().to_string(),
        };
        Some(Annotation::new_link(LinkAnnotation::new_with_quad_points(areas, self.target(to)?), Some(said)))
    }

    /// The headings of the text, those of lower levels under those above them.
    pub fn outline(&self) -> Outline {
        /// Takes the headings at this level or below it off the list.
        fn under(
            all: &mut std::iter::Peekable<impl Iterator<Item = (usize, OutlineNode)>>,
            level: usize,
        ) -> Vec<OutlineNode> {
            let mut out = Vec::new();
            while let Some((own, mut node)) = all.next_if(|(l, _)| *l >= level) {
                under(all, own + 1).into_iter().for_each(|k| node.push_child(k));
                out.push(node);
            }
            out
        }
        let layout = self.source.layout;
        let headings = self.source.snapshot.body().paras().into_iter().filter_map(|p| {
            let shown = layout.shown(p.id).filter(|s| !s.shaped.hidden)?;
            let level = shown.format.outline?;
            let text = format!("{} {}", shown.shaped.said.trim(), title(shown)).trim().to_string();
            (!text.is_empty()).then_some(())?;
            Some((level, OutlineNode::new(text, self.to(Pos { para: p.id, at: 0 })?)))
        });
        let all = under(&mut headings.collect::<Vec<_>>().into_iter().peekable(), 0);
        let mut out = Outline::new();
        // The title of the whole document alone would say little.
        let one = all.len() == 1;
        all.into_iter().for_each(|n| out.push_child(n.with_open(one)));
        out
    }
}

/// What a heading says.
pub fn title(shown: &ParaBox) -> String {
    Says::of(shown).shown(&shown.shaped, 0..u32::MAX)
}

/// An address with only the characters that one may have. What is written with `%` already stays.
fn plain(address: &str) -> String {
    let mut out = String::with_capacity(address.len());
    for b in address.trim().bytes() {
        if b.is_ascii_graphic() && !b"\"<>\\^`{|}".contains(&b) {
            out.push(b.into());
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
