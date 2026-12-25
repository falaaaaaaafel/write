//! Chapter numbers, and lists of which each level is set.
use crate::{Error, Session};
use std::{collections::HashMap, sync::Arc};
use write_doc::{
    Pos, Snapshot,
    format::Formats,
    levels::{CHAPTERS, LevelDraft, Levels, ListDraft, chapters},
    lists::{ListKind, list_props},
    model::*,
    numbering::Label,
};

/// How the headings are numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapters {
    None,
    /// One of those that are offered.
    Scheme(usize),
    /// Another one.
    Own,
}

/// The levels of a list, to change them.
#[derive(Clone, Debug, PartialEq)]
pub struct ListLevels {
    /// The list, unless this would be a new one.
    pub list: Option<i32>,
    pub levels: Levels,
    /// The level to look at first.
    pub at: usize,
}

impl ListLevels {
    fn draft(&self) -> ListDraft {
        (self.list, self.levels.clone())
    }
}

/// What a paragraph changes when its style gets a number or loses it.
struct Fresh {
    para: Arc<Para>,
    /// The properties without a number of its own.
    props: Option<Props>,
    /// The letters of a number that was typed.
    typed: Option<(usize, usize)>,
}

impl Session {
    pub fn chapters(&self) -> Chapters {
        let f = &self.layout().formats;
        let Some(now) = f.chapter_lists().first().and_then(|n| f.levels(*n)) else { return Chapters::None };
        (0..CHAPTERS).find(|n| chapters(*n) == now).map_or(Chapters::Own, Chapters::Scheme)
    }

    /// Numbers the headings with one of the schemes that are offered, or not at all.
    pub fn set_chapters(&mut self, scheme: Option<usize>) -> Result<(), Error> {
        let f = &self.layout().formats;
        let lists = f.chapter_lists();
        let bare = |l: LevelDraft| if l.is_heading() { LevelDraft { style: None, ..l } } else { l };
        let new = match scheme {
            Some(n) => vec![self.with_scheme(lists.first().copied(), chapters(n))],
            None => lists.iter().filter_map(|n| Some((Some(*n), f.levels(*n)?.map(bare)))).collect(),
        };
        self.put_levels(&new, &[])
    }

    /// Where a scheme goes: into the list that the headings have, unless something else is in there as well. That
    /// keeps its numbers. When it tells those of the chapters, it has to stay in their list.
    fn with_scheme(&self, list: Option<i32>, scheme: Levels) -> ListDraft {
        let Some((num, now)) = list.and_then(|n| Some((n, self.layout().formats.levels(n)?))) else {
            return (None, scheme);
        };
        let others = self.others_in(num, &now);
        if !(0..9).any(|l| others[l] && now[l].tells_heading(l, &now)) {
            return (list.filter(|_| !others.contains(&true)), scheme);
        }
        let mut levels = scheme;
        for (l, old) in now.into_iter().enumerate().filter(|(l, old)| others[*l] && !old.is_heading()) {
            levels[l] = old;
        }
        (list, levels)
    }

    /// The levels of a list that something else than the headings has.
    fn others_in(&self, num: i32, levels: &Levels) -> [bool; 9] {
        let f = &self.layout().formats;
        let mut out = std::array::from_fn(|l| levels[l].style.is_some() && !levels[l].is_heading());
        let headings: Vec<&Arc<str>> =
            (1..=9).filter_map(|n| f.named(&format!("heading {n}"))).map(|s| &s.id).collect();
        for story in &self.snapshot().stories {
            for p in story.paras().into_iter().filter(|p| !headings.contains(&&f.style_of(&p.props))) {
                // Lists that count together have the same levels.
                if let Some((n, l)) = f.list_of(p)
                    && f.numbering.list(n) == f.numbering.list(num)
                {
                    out[l] = true;
                }
            }
        }
        out
    }

    /// The levels of the chapter numbers, or a scheme to begin with.
    pub fn chapter_levels(&self) -> ListLevels {
        let f = &self.layout().formats;
        let lists = f.chapter_lists();
        // Headings can have more than one list. That around the caret goes first.
        let here = self.list_of(self.selection().head.para).filter(|h| lists.contains(&h.0));
        let found = here.map(|h| h.0).or(lists.first().copied()).and_then(|n| Some((n, f.levels(n)?)));
        let (list, levels) = found.map_or_else(|| (None, chapters(0)), |(n, levels)| (Some(n), levels));
        ListLevels { list, levels, at: here.map_or(0, |h| h.1) }
    }

    /// The levels of the list around the caret. Outside of one, and in one with bullets, that is a new list.
    pub fn list_levels(&self) -> ListLevels {
        let f = &self.layout().formats;
        let here = self.list_of(self.selection().head.para);
        let here = here.filter(|(n, at)| !matches!(f.numbering.kind(*n, *at), Some(ListKind::Bullet { .. })));
        let found = here.and_then(|(n, at)| Some(ListLevels { list: Some(n), levels: f.levels(n)?, at }));
        let new = || ListLevels { list: None, levels: chapters(0).map(|l| LevelDraft { style: None, ..l }), at: 0 };
        found.unwrap_or_else(new)
    }

    /// Gives a list these levels. A new one is for the selected paragraphs, unless a style brings it.
    pub fn set_levels(&mut self, new: &ListLevels) -> Result<(), Error> {
        // Word has no room for more (NU-08). What a file has already stays.
        let old = new.list.and_then(|n| self.layout().formats.levels(n));
        let numbers = self.level_numbers(new)?;
        let long = |l: &usize| {
            let text = &new.levels[*l].text;
            let known = old.as_ref().is_some_and(|o| o[*l].text == *text);
            !known && (numbers[*l].chars().count() > 31 || text.matches('%').count() > 9)
        };
        if let Some(l) = (0..9).find(long) {
            return Err(Error::LongNumber(l + 1));
        }
        let chosen = match new.list {
            None if new.levels.iter().all(|l| l.style.is_none()) => {
                self.parts().into_iter().map(|p| p.para.id).collect()
            }
            _ => vec![],
        };
        self.put_levels(&[new.draft()], &chosen)
    }

    /// Puts lists into the document. The chosen paragraphs get the first one.
    fn put_levels(&mut self, lists: &[ListDraft], chosen: &[NodeId]) -> Result<(), Error> {
        if lists.is_empty() {
            return Ok(());
        }
        let (plan, nums) = self.snapshot().with_levels(lists).map_err(Error::Edit)?;
        let fresh = self.fresh(&plan, &nums);
        self.dress(|e| {
            let num = e.keep_levels(lists)?[0];
            for f in &fresh {
                if let Some(props) = &f.props {
                    e.set_props(f.para.id, props)?;
                }
                if let Some((from, to)) = f.typed {
                    let at = |at| Pos { para: f.para.id, at };
                    e.delete(at(from), at(to))?;
                }
            }
            for id in chosen {
                let props = e.para(*id)?.props.with("numPr", Some(&list_props(num, 0))).with("ind", None);
                e.set_props(*id, &props)?;
            }
            Ok(())
        })
    }

    /// The paragraphs that must change so that the number of their style is the only one they have.
    fn fresh(&self, plan: &Snapshot, nums: &[i32]) -> Vec<Fresh> {
        let (was, is) = (self.layout().formats.clone(), Formats::new(plan));
        // Whether each style has a level in one of the lists now, and whether it had one.
        let linked = |f: &Formats, style: &str| {
            let mut all = nums.iter().filter_map(|n| f.levels(*n)).flatten();
            f.info(style).is_some_and(|s| all.any(|l| l.style.is_some_and(|n| n.eq_ignore_ascii_case(&s.name))))
        };
        let mut known: HashMap<Arc<str>, (bool, bool)> = HashMap::new();
        let mut out = Vec::new();
        for story in &plan.stories {
            let old = was.labels(story);
            let mut here = Vec::new();
            let mut all = Vec::new();
            for p in story.paras() {
                let style = is.style_of(&p.props);
                let (now, before) =
                    *known.entry(style.clone()).or_insert_with(|| (linked(&is, &style), linked(&was, &style)));
                let own = p.props.el("numPr").and_then(|e| e.get("w:numId")?.val()?.parse::<i32>().ok());
                // A list that a heading was given on purpose stays, as does the wish to have none.
                let gives_way = own.is_some_and(|o| o != 0 && if now { !before } else { before && nums.contains(&o) });
                let props = gives_way.then(|| p.props.with("numPr", None).with("ind", None));
                let new = props.clone().map_or_else(|| p.clone(), |props| Para { props, ..Para::clone(p) }.into());
                all.push(Block::Para(new));
                here.push(Fresh { para: p.clone(), props, typed: None });
            }
            let labels = is.labels(&Story { part: story.part.clone(), blocks: all });
            // A title can begin with a digit of its own. That is the number only where all have theirs.
            let mut counts = [(0, 0); 9];
            let mut unsure = Vec::new();
            for (n, f) in here.iter_mut().enumerate().filter(|(_, f)| !f.para.is_empty()) {
                let Some(new) = labels.get(&f.para.id).filter(|_| !old.contains_key(&f.para.id)) else { continue };
                let typed = typed_number(&f.para, &new.text);
                let (all, with) = &mut counts[new.level];
                (*all, *with) = (*all + 1, *with + usize::from(typed.is_some()));
                f.typed = typed.as_ref().map(|t| t.at);
                if typed.is_some_and(|t| !t.sure) {
                    unsure.push((n, new.level));
                }
            }
            for (n, level) in unsure {
                let (all, with) = counts[level];
                if with < all || all < 2 {
                    here[n].typed = None;
                }
            }
            out.extend(here.into_iter().filter(|f| f.props.is_some() || f.typed.is_some()));
        }
        out
    }

    /// What would stand in front of the text at each level, if the list had these.
    pub fn level_numbers(&self, new: &ListLevels) -> Result<[String; 9], Error> {
        let (plan, nums) = self.snapshot().with_levels(&[new.draft()]).map_err(Error::Edit)?;
        let para = |l: usize| {
            let props = Props::default().with("numPr", Some(&list_props(nums[0], l)));
            Block::Para(
                Para { id: NodeId::aside(l), attrs: String::new(), props, text: String::new(), runs: vec![] }.into(),
            )
        };
        let labels = Formats::new(&plan).labels(&Story { part: String::new(), blocks: (0..9).map(para).collect() });
        // The signs of bullets belong to fonts of their own.
        let text = |l: &Label| if l.bullet { "•".into() } else { l.text.clone() };
        Ok(std::array::from_fn(|l| labels.get(&NodeId::aside(l)).map_or(String::new(), text)))
    }
}

/// A number that somebody typed in front of the text and that the list has as well.
struct Typed {
    at: (usize, usize),
    /// Whether it can be nothing else. A lone digit in front of a word can be part of a title.
    sure: bool,
}

fn typed_number(p: &Para, number: &str) -> Option<Typed> {
    let text: Vec<char> = p.text.chars().collect();
    let number: Vec<char> = number.trim().chars().collect();
    let from = text.iter().position(|c| *c != OBJECT && *c != ' ')?;
    let rest = &text[from..];
    let len = number.len();
    let same = |(a, b): (&char, &char)| a.to_lowercase().eq(b.to_lowercase()) || *a == '\u{A0}' && *b == ' ';
    if len == 0 || rest.len() < len || !rest.iter().zip(&number).all(same) {
        return None;
    }
    let sign = rest.get(len).is_some_and(|c| matches!(c, '.' | ')' | ':')) as usize;
    let gap = rest[len + sign..].iter().take_while(|c| matches!(c, ' ' | '\t' | '\u{A0}')).count();
    let ends = rest.get(len + sign).is_none_or(|c| *c == '\n');
    let sure = sign > 0 || rest.get(len) != Some(&' ') || number.iter().any(|c| !c.is_alphanumeric());
    (gap > 0 || ends).then_some(Typed { at: (from, from + len + sign + gap), sure })
}
