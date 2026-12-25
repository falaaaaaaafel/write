//! What headers and footers tell about the text on their page, such as the title of its chapter.
use crate::{
    engine::Scene,
    page::{Placed, What},
    section::Section,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use write_doc::{
    code::Code,
    field::Field,
    model::{IdMap, NodeId},
    refs::Refs,
};

/// What such fields show on a page, by their code.
pub(crate) type Told = Arc<[(String, String)]>;

/// The text that such fields can be about.
#[derive(Default)]
pub(crate) struct Running {
    codes: Vec<Source>,
}

struct Source {
    code: String,
    /// Whether it is about the last text on the page and not the first.
    last: bool,
    texts: Vec<(NodeId, String)>,
    /// Which of them a paragraph is.
    at: IdMap<usize>,
}

/// How far the pages went on in the text of each field.
pub(crate) type Reached = HashMap<usize, usize>;

impl Running {
    pub fn new(scene: &Scene, sections: &[Section]) -> Running {
        let parts: HashSet<&String> =
            sections.iter().flat_map(|s| s.headers.values().chain(s.footers.values())).collect();
        let fields = parts.into_iter().filter_map(|p| scene.snap.story(p)).flat_map(|s| s.fields());
        let mut codes: Vec<String> = fields.filter(|f| f.name() == "STYLEREF").map(|f| f.code).collect();
        codes.sort();
        codes.dedup();
        if codes.is_empty() {
            return Running::default();
        }
        let refs = Refs::new(&scene.snap, &scene.formats, &|_| None);
        let source = |code: String| {
            let parts = Code::read(&code);
            let texts = refs.styled_texts(&parts);
            let at = texts.iter().enumerate().map(|(n, t)| (t.0, n)).collect();
            Source { code, last: parts.has('l'), texts, at }
        };
        Running { codes: codes.into_iter().map(source).filter(|s| !s.texts.is_empty()).collect() }
    }

    /// What the fields show on a page. The nearest text before the page counts where the page has none, and
    /// else the first one after it.
    pub fn on(&self, page: &[Placed], reached: &mut Reached) -> Told {
        let tell = |(n, s): (usize, &Source)| {
            let paras = page.iter().filter_map(|p| match &p.what {
                What::Text { para, .. } => s.at.get(&para.para.id).copied(),
                _ => None,
            });
            let (mut first, mut last) = (None, None);
            for p in paras {
                first.get_or_insert(p);
                last = Some(p);
            }
            let shown = if s.last { last } else { first }.or(reached.get(&n).copied()).unwrap_or(0);
            reached.extend(last.map(|l| (n, l)));
            (s.code.clone(), s.texts[shown].1.clone())
        };
        self.codes.iter().enumerate().map(tell).collect()
    }
}

/// What a field shows in a header.
pub(crate) fn told(all: &Told, field: &Field) -> Option<String> {
    all.iter().find(|(code, _)| *code == field.code).map(|t| t.1.clone())
}
