//! What one layout leaves behind for the next. Pages up to a change stay as they are, and so do
//! the pages after it from the first one that begins the same way as before.
use crate::{
    chapters::Chapters,
    engine::Scene,
    flow::{Draft, Item, State, Stretch},
    page::Page,
    running::Told,
    section::Section,
};
use std::{collections::HashSet, sync::Arc};
use write_doc::{NoteKind, NoteRef};

/// How a page began.
#[derive(Clone)]
pub(crate) struct Start {
    pub page: usize,
    pub state: State,
    /// Everything before this page depends only on items before this one.
    pub seen: usize,
    pub stuck: usize,
}

/// A page with its text, and what became of it with headers and notes.
#[derive(Clone)]
pub(crate) struct Done {
    pub draft: Arc<Draft>,
    pub made: Option<Made>,
}

#[derive(Clone)]
pub(crate) struct Made {
    pub page: Arc<Page>,
    /// The number of the chapter that it is in, as it shows.
    pub chapter: Arc<str>,
    pub told: Told,
    /// Pages in the document and in the section, if the page may show them.
    pub counts: Option<(i32, i32)>,
}

pub(crate) struct Past {
    pub scene: Arc<Scene>,
    pub items: Vec<Item>,
    pub stretches: Arc<Vec<Stretch>>,
    pub sections: Arc<Vec<Section>>,
    pub chapters: Arc<Chapters>,
    pub starts: Vec<Start>,
    pub done: Vec<Done>,
    pub stuck: usize,
    /// The number of pages that fields in the text were given, and whether there are any about pages.
    pub pages: i32,
    pub counts_pages: bool,
}

/// What two versions of a document have in common, counted in items.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Common {
    /// The first item that differs.
    pub head: usize,
    /// From this item of the new version on, all are the same again.
    pub tail: usize,
    /// How far those have moved.
    pub shift: isize,
}

impl Past {
    /// Compares with a new version. `None` when something changed that all pages depend on. The
    /// definitions are the same for all that was laid out, or else there is no past.
    pub fn common(
        &self,
        scene: &Scene,
        items: &[Item],
        stretches: &[Stretch],
        sections: &[Section],
        chapters: &Chapters,
    ) -> Option<Common> {
        let (was, is) = (&self.scene, scene);
        let counted = self.counts_pages && (self.pages != self.done.len() as i32 || !self.chapters.same(chapters));
        if counted || self.sections.len() != sections.len() || self.stretches.len() != stretches.len() {
            return None;
        }
        let aside = |s: &Scene| s.aside.iter().map(|(k, (g, _))| (*k, Arc::as_ptr(g))).collect::<HashSet<_>>();
        if aside(was) != aside(is) {
            return None;
        }
        for (n, (a, b)) in self.sections.iter().zip(sections).enumerate() {
            let foot = |s: &Scene| s.rules.options(n, NoteKind::Foot).clone();
            if !a.alike(b) || foot(was) != foot(is) {
                return None;
            }
        }

        // Mostly nothing at all is different here, which saves looking at every paragraph.
        let labels = was.labels != is.labels;
        let mut notes: HashSet<&NoteRef> = HashSet::new();
        let differs = |n: &NoteRef| {
            let group = |s: &Scene| s.notes.get(n).map(|(g, _)| Arc::as_ptr(g));
            was.marks.get(n) != is.marks.get(n) || group(was) != group(is)
        };
        notes.extend(was.notes.keys().chain(is.notes.keys()).filter(|n| differs(n)));
        notes.extend(was.marks.keys().chain(is.marks.keys()).filter(|n| differs(n)));
        let same = |a: &Item, b: &Item| {
            let mut same = a.block.same(&b.block) && a.own_mark == b.own_mark && a.part == b.part;
            if same && (labels || !notes.is_empty()) {
                b.block.each_para(&mut |p| {
                    same &= !labels || was.labels.get(&p.id) == is.labels.get(&p.id);
                    same &= notes.is_empty() || !NoteRef::all_in(p).any(|(_, n, _)| notes.contains(&n));
                });
            }
            same
        };
        let head = self.items.iter().zip(items).take_while(|(a, b)| same(a, b)).count();
        let most = self.items.len().min(items.len()) - head;
        let tail = self.items.iter().rev().zip(items.iter().rev()).take(most).take_while(|(a, b)| same(a, b)).count();
        let common = Common { head, tail: items.len() - tail, shift: items.len() as isize - self.items.len() as isize };

        // Stretches have to begin and end at the same places.
        let fits = |(a, b): (&Stretch, &Stretch)| {
            let end = |s: &Stretch| s.items.end;
            (end(a) == end(b) && end(b) <= head)
                || (end(b) >= common.tail && end(b) as isize == end(a) as isize + common.shift)
        };
        self.stretches.iter().zip(stretches).all(fits).then_some(common)
    }

    /// The headers and footers that have changed.
    pub fn margins(&self, scene: &Scene, sections: &[Section]) -> HashSet<String> {
        let parts = sections.iter().flat_map(|s| s.headers.values().chain(s.footers.values()));
        let differs = |part: &&String| match (self.scene.snap.story(part), scene.snap.story(part)) {
            (Some(a), Some(b)) => !a.same(b),
            (a, b) => a.is_some() || b.is_some(),
        };
        parts.collect::<HashSet<_>>().into_iter().filter(differs).cloned().collect()
    }

    /// The last page start that nothing changed before.
    pub fn resume(&self, common: &Common) -> Option<usize> {
        // An empty paragraph at the end of a section looks at the item before it.
        self.starts.iter().rposition(|s| s.seen <= common.head)
    }

    /// The page that began just like this one, when all that follows is the same too.
    pub fn same_start(&self, now: &State, common: &Common) -> Option<usize> {
        if now.item <= common.tail {
            return None;
        }
        let item = now.item.checked_add_signed(-common.shift)?;
        let from = self.starts.partition_point(|s| s.state.item < item);
        let list = self.starts[from..].iter().take_while(|s| s.state.item == item);
        list.enumerate().find(|(_, s)| s.state.begins_like(now, common.shift)).map(|(n, _)| from + n)
    }
}
