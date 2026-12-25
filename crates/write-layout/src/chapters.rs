//! Which chapter a page is in, for page numbers such as 2-1 (HD-10).
use crate::{
    engine::Scene,
    flow::Item,
    page::{Placed, What},
    section::Section,
};
use std::{collections::HashMap, sync::Arc};
use write_doc::model::NodeId;

/// The numbered headings of a document, if any of its pages show the number of their chapter.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Chapters {
    /// Level and number of each heading.
    headings: HashMap<NodeId, (usize, Arc<str>)>,
    /// By level: the item that a heading is in, and its number.
    levels: [Vec<(usize, Arc<str>)>; 9],
}

impl Chapters {
    pub fn new(scene: &Scene, items: &[Item], sections: &[Section]) -> Chapters {
        let mut out = Chapters::default();
        if sections.iter().all(|s| s.chapter.is_none()) {
            return out;
        }
        out.headings = scene.formats.chapters(scene.snap.body(), &scene.labels);
        for (n, item) in items.iter().enumerate() {
            item.block.each_para(&mut |p| {
                if let Some((level, number)) = out.headings.get(&p.id) {
                    out.levels[*level].push((n, number.clone()));
                }
            });
        }
        out
    }

    /// Whether the headings say the same, wherever they are.
    pub fn same(&self, other: &Chapters) -> bool {
        self.headings == other.headings
    }

    /// The number of the chapter that an item is in.
    pub fn at(&self, level: usize, item: usize) -> Option<&Arc<str>> {
        let all = &self.levels[level];
        all[..all.partition_point(|h| h.0 <= item)].last().map(|h| &h.1)
    }

    /// The headings that begin on a page.
    pub fn on<'a>(&'a self, page: &'a [Placed]) -> impl Iterator<Item = &'a (usize, Arc<str>)> {
        let begins = |p: &'a Placed| match &p.what {
            What::Text { para, lines, .. } if lines.start == 0 => self.headings.get(&para.para.id),
            _ => None,
        };
        page.iter().filter(|_| !self.headings.is_empty()).filter_map(begins)
    }
}
