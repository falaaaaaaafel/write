//! Changing how the selected text looks.
use crate::{
    Error, Session, Toggle,
    look::{Part, shows},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use write_doc::{
    CharChange, Editor, Like, ParaChange, Selection, Setting, StyleDraft,
    format::*,
    lists::{ListKind, list_props},
    model::*,
};

/// A style to choose from.
#[derive(Clone, Debug)]
pub struct StyleChoice {
    /// Has no id while the document does not have this style yet.
    pub draft: StyleDraft,
    pub para: ParaFormat,
    pub letters: CharFormat,
    /// Whether it is one of those that are offered first.
    pub quick: bool,
}

/// The styles to choose from, with the definitions they were made from.
pub(crate) type Choices = (Arc<Formats>, Arc<[StyleChoice]>);

/// What can be done with the number in front of a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// Whether there is an earlier list that could go on here.
    pub can_continue: bool,
}

/// Works out each change only once, as most letters of a text have the same properties.
struct Turn<'a> {
    formats: &'a Formats,
    changes: &'a [CharChange],
    known: HashMap<((Arc<str>, usize), Props), Props>,
}

impl Turn<'_> {
    fn turn(&mut self, at: &Part, style: &str, props: &Props) -> Props {
        let make = || {
            let step = |p: Props, c: &CharChange| self.formats.change_run(style, at.cell.as_deref(), &p, c);
            self.changes.iter().fold(props.clone(), step)
        };
        self.known.entry((at.place(), props.clone())).or_insert_with(make).clone()
    }
}

/// Formatting by hand that most of a paragraph has. A new style replaces it, while the few words
/// that were made to stand out go on doing so.
fn common(p: &Para) -> HashSet<(String, String)> {
    let mut lengths: HashMap<(&str, &str), usize> = HashMap::new();
    let mut all = 0;
    for r in p.runs.iter().filter(|r| shows(r)) {
        all += r.len;
        r.props.iter().filter(|(k, _)| *k != "rStyle").for_each(|kv| *lengths.entry(kv).or_default() += r.len);
    }
    let most = lengths.into_iter().filter(|(_, n)| n * 2 > all);
    most.map(|((k, v), _)| (k.to_string(), v.to_string())).collect()
}

impl Session {
    /// Changes the document around the selection, which stays as it is.
    pub(crate) fn dress(&mut self, f: impl FnOnce(&mut Editor) -> write_doc::Result<()>) -> Result<(), Error> {
        self.dress_near(|e, _| f(e))
    }

    /// Like [`Self::dress`], for changes that can take the place of the selection away. `f` moves it then.
    pub(crate) fn dress_near(
        &mut self,
        f: impl FnOnce(&mut Editor, &mut Selection) -> write_doc::Result<()>,
    ) -> Result<(), Error> {
        self.end_composing();
        self.settle_typing();
        let (keep, at_end) = (self.selection, self.at_end);
        let mut after = keep;
        let after = self.doc.edit(Some(keep), |e| f(e, &mut after).map(|()| Some(after))).map_err(Error::Edit)?;
        self.show(after);
        self.at_end = at_end;
        Ok(())
    }

    // --- Letters --------------------------------------------------------------------------------

    /// Changes how the selected letters look. With only a caret, that is the word around it, or else
    /// what is typed next.
    pub fn format(&mut self, change: &CharChange) -> Result<(), Error> {
        self.format_all(std::slice::from_ref(change))
    }

    /// Like [`Self::format`], for several changes in one step.
    pub fn format_all(&mut self, changes: &[CharChange]) -> Result<(), Error> {
        let mut parts = self.parts();
        if !self.any_selected() {
            let Some(p) = parts.first_mut() else { return Ok(()) };
            let (first, last) = self.edges(self.selection.head);
            if let Some(word) = self.word_around() {
                p.range = word;
            } else if first && last {
                // What does not show, as a page number 0 in Roman figures, looks like the rest of the line.
                (p.range, p.mark) = (0..p.para.len(), true);
            } else {
                let now = self.typing();
                let formats = &self.layout().formats;
                let step = |now: Props, c: &CharChange| formats.change_run(&p.style, p.cell.as_deref(), &now, c);
                self.pending = Some(changes.iter().fold(now, step));
                self.settle_typing();
                return Ok(());
            }
        }
        self.format_parts(&parts, changes)
    }

    fn format_parts(&mut self, parts: &[Part], changes: &[CharChange]) -> Result<(), Error> {
        let formats = self.layout().formats.clone();
        self.dress(|e| {
            let mut t = Turn { formats: &formats, changes, known: HashMap::new() };
            for p in parts {
                e.restyle(p.para.id, p.range.clone(), |r| t.turn(p, &p.style, &r.props))?;
                if p.mark {
                    e.restyle_mark(p.para.id, |m| t.turn(p, &p.style, m))?;
                }
            }
            Ok(())
        })
    }

    /// Turns something on, or off when all of the selection has it already.
    pub fn toggle(&mut self, t: Toggle) -> Result<(), Error> {
        let on = !self.look().has(t);
        self.format(&t.change(on))
    }

    // --- The look of other text -----------------------------------------------------------------

    /// How the start of the selection looks, to give to other text. The paragraph counts when its end is
    /// selected or nothing is, as in Word.
    pub fn copy_look(&self) -> Option<Like> {
        let parts = self.parts();
        let first = parts.first()?;
        let whole = !self.any_selected() || first.mark;
        Some(Like {
            style: first.style.clone(),
            cell: first.cell.clone(),
            letters: self.first_letters(),
            para: whole.then(|| first.para.props.clone()),
        })
    }

    /// Gives the selection the look of other text. With only a caret, that is for the word around it, and
    /// for the paragraph when the look has one.
    pub fn paste_look(&mut self, like: &Like) -> Result<(), Error> {
        let mut parts = self.parts();
        let lone = !self.any_selected();
        if lone {
            let word = self.word_at_caret();
            parts
                .iter_mut()
                .for_each(|p| (p.range, p.mark) = (word.clone().unwrap_or(p.range.clone()), p.para.is_empty()));
        }
        let several = parts.len() > 1;
        let formats = self.layout().formats.clone();
        self.dress(|e| {
            let mut known: HashMap<((Arc<str>, usize), Props), Props> = HashMap::new();
            for p in &parts {
                let para = like.para.as_ref().filter(|_| lone || several || p.mark || covers(p));
                let new = para.map_or(p.para.props.clone(), |l| formats.para_like(&p.para.props, l));
                if new != p.para.props {
                    e.set_props(p.para.id, &new)?;
                }
                let style = formats.style_of(&new);
                let place = (style.clone(), p.place().1);
                let mut look = |r: &Props| {
                    let make = || formats.run_like(&style, p.cell.as_deref(), r, like);
                    known.entry((place.clone(), r.clone())).or_insert_with(make).clone()
                };
                e.restyle(p.para.id, p.range.clone(), |r| look(&r.props))?;
                if p.mark || para.is_some() {
                    e.restyle_mark(p.para.id, look)?;
                }
            }
            Ok(())
        })
    }

    // --- Paragraphs -----------------------------------------------------------------------------

    /// Changes the selected paragraphs, all of it in one step.
    pub fn format_paras(&mut self, changes: &[ParaChange]) -> Result<(), Error> {
        let formats = self.layout().formats.clone();
        let parts = self.parts();
        // Text goes along with the paragraph that it is in.
        let way = changes.iter().find_map(|c| if let ParaChange::FromRight(on) = c { Some(*on) } else { None });
        self.dress(|e| {
            for p in &parts {
                let by = Setting { formats: &formats, cell: p.cell.as_deref() };
                way.map_or(Ok(()), |on| e.turn(p.para.id, on, by))?;
                let was = e.para(p.para.id)?.props.clone();
                let step = |now: Props, c: &ParaChange| formats.change_para(&formats.style_of(&now), by.cell, &now, c);
                let new = changes.iter().fold(was.clone(), step);
                if new != was {
                    e.set_props(p.para.id, &new)?;
                }
            }
            Ok(())
        })?;
        if let Some(on) = way {
            self.led.extend(parts.iter().map(|p| (p.para.id, on)));
        }
        Ok(())
    }

    /// Takes away what was set by hand. Whole paragraphs also go back to the usual style.
    pub fn clear(&mut self) -> Result<(), Error> {
        let mut parts = self.parts();
        let lone = !self.any_selected();
        if parts.len() == 1 && !lone && !covers(&parts[0]) {
            return self.format_parts(&parts, &[CharChange::Clear]);
        }
        if lone {
            parts.iter_mut().for_each(|p| (p.range, p.mark) = (0..p.para.len(), true));
        }
        let formats = self.layout().formats.clone();
        let usual = formats.default_style().clone();
        self.dress(|e| {
            let changes = [CharChange::Clear];
            let mut t = Turn { formats: &formats, changes: &changes, known: HashMap::new() };
            for p in &parts {
                let new = formats.change_para(&usual, None, &p.para.props, &ParaChange::Style(usual.clone()));
                if new != p.para.props {
                    e.set_props(p.para.id, &new)?;
                }
                e.restyle(p.para.id, p.range.clone(), |r| t.turn(p, &usual, &r.props))?;
                e.restyle_mark(p.para.id, |m| t.turn(p, &usual, m))?;
            }
            Ok(())
        })
    }

    // --- Lists ----------------------------------------------------------------------------------

    pub(crate) fn list_of(&self, id: NodeId) -> Option<(i32, usize)> {
        self.layout().shown(id)?.format.list
    }

    /// The paragraphs of the text around the selection that are in the same list as `num`.
    fn members(&self, near: NodeId, num: i32) -> Vec<Arc<Para>> {
        let mut all = self.flow(near);
        all.retain(|p| self.list_of(p.id).is_some_and(|l| l.0 == num));
        all
    }

    /// Makes the selected paragraphs a list of this kind, or takes them out of theirs. With only a
    /// caret in a list, all of that list changes.
    pub fn set_list(&mut self, kind: Option<&ListKind>) -> Result<(), Error> {
        let Some(kind) = kind else { return self.format_paras(&[ParaChange::List(None)]) };
        let formats = self.layout().formats.clone();
        let mut chosen: Vec<Arc<Para>> = self.parts().into_iter().map(|p| p.para).collect();
        // Empty paragraphs between others are there for the space and are not items.
        if chosen.iter().any(|p| !p.is_empty()) {
            chosen.retain(|p| !p.is_empty() || chosen_alone(self, p.id));
        }
        let (Some(first), Some(last)) = (chosen.first().cloned(), chosen.last().cloned()) else { return Ok(()) };
        let here = self.list_of(first.id);
        let level = here.map_or(0, |l| l.1);
        // The list right before or after goes on, when it is of this kind.
        let beside = [(first.id, false), (last.id, true)].into_iter().find_map(|(id, after)| {
            let n = self.neighbour(id, after).filter(|n| self.beside(id, n.id))?;
            let (num, at) = self.list_of(n.id)?;
            (formats.numbering.kind(num, at)? == *kind && here.is_none_or(|l| l.0 != num)).then_some(num)
        });
        let whole = here.filter(|_| !self.any_selected());
        if let Some((num, _)) = whole {
            chosen = self.members(first.id, num);
            chosen.retain(|p| p.id == first.id || p.props.has("numPr"));
        }
        let levels: Vec<usize> = chosen.iter().map(|p| self.list_of(p.id).map_or(0, |l| l.1)).collect();
        self.dress(|e| {
            let num = match (whole, beside) {
                (Some((old, _)), _) => e.vary_list(old, level, kind)?,
                (None, Some(num)) => num,
                (None, None) => e.new_list(kind, level)?,
            };
            for (p, level) in chosen.iter().zip(levels) {
                let change = ParaChange::List(Some((num, level)));
                e.set_props(p.id, &formats.change_para(&formats.style_of(&p.props), None, &p.props, &change))?;
            }
            Ok(())
        })
    }

    /// Makes a list, or ends it when the selection is one of this kind already.
    pub fn toggle_list(&mut self, kind: &ListKind) -> Result<(), Error> {
        let same = self.look().list().is_some_and(|k| k == *kind);
        self.set_list((!same).then_some(kind))
    }

    /// What can be done with the number of the first selected paragraph, if it has one.
    pub fn numbers(&self) -> Option<Numbers> {
        let first = self.parts().first()?.para.id;
        let (num, level) = self.list_of(first)?;
        let kind = self.layout().formats.numbering.kind(num, level)?;
        let numbered = !matches!(kind, ListKind::Bullet { .. });
        numbered.then(|| Numbers { can_continue: self.earlier_list(first).is_some() })
    }

    /// The nearest list before this paragraph that has the same kind of numbers and is another.
    fn earlier_list(&self, id: NodeId) -> Option<i32> {
        let (num, level) = self.list_of(id)?;
        let numbering = &self.layout().formats.numbering;
        let kind = numbering.kind(num, level)?;
        let flow = self.flow(id);
        let before = flow.iter().take_while(|p| p.id != id).filter_map(|p| self.list_of(p.id));
        before
            .filter(|(n, at)| *n != num && *at == level && numbering.kind(*n, *at).as_ref() == Some(&kind))
            .last()
            .map(|l| l.0)
    }

    /// Lets this paragraph and what follows of its list use another list.
    fn part_list(
        &mut self,
        other: impl FnOnce(&mut Editor, i32, usize) -> write_doc::Result<i32>,
    ) -> Result<(), Error> {
        let Some(first) = self.parts().first().map(|p| p.para.id) else { return Ok(()) };
        let Some((num, level)) = self.list_of(first) else { return Ok(()) };
        let rest: Vec<_> = self.members(first, num).into_iter().skip_while(|p| p.id != first).collect();
        let levels: Vec<usize> = rest.iter().filter_map(|p| Some(self.list_of(p.id)?.1)).collect();
        self.dress(|e| {
            let new = other(e, num, level)?;
            for (p, level) in rest.iter().zip(levels) {
                e.set_prop(p.id, "numPr", Some(&list_props(new, level)))?;
            }
            Ok(())
        })
    }

    /// Lets the numbers begin anew at the first selected paragraph.
    pub fn restart_numbers(&mut self, start: i32) -> Result<(), Error> {
        self.part_list(|e, num, level| e.restart_list(num, level, start))
    }

    /// Lets the numbers go on from the list before this one.
    pub fn continue_numbers(&mut self) -> Result<(), Error> {
        let before = self.parts().first().and_then(|p| self.earlier_list(p.para.id));
        before.map_or(Ok(()), |num| self.part_list(|_, _, _| Ok(num)))
    }

    // --- Styles ---------------------------------------------------------------------------------

    /// The styles for paragraphs and letters, in the order in which they are offered.
    pub fn styles(&self) -> Arc<[StyleChoice]> {
        let f = &self.layout().formats;
        if let Some((of, styles)) = &*self.choices.borrow()
            && Arc::ptr_eq(of, f)
        {
            return styles.clone();
        }
        let snap = self.snapshot();
        let own = f.list.iter().filter(|s| !s.hidden && matches!(s.kind, StyleKind::Paragraph | StyleKind::Character));
        // A character style that goes with a paragraph style is used through that one.
        let own = own.filter(|s| s.kind == StyleKind::Paragraph || s.link.is_none());
        let own = own.filter_map(|s| Some((StyleDraft::of(snap, &s.id)?, s.priority, s.quick || f.is_default(&s.id))));
        let new = StyleDraft::missing(f).into_iter().map(|(d, order)| (d, order, true));
        let mut all: Vec<_> = own.chain(new).collect();
        let usual = |d: &StyleDraft| d.id.as_deref() == Some(f.default_style());
        all.sort_by_key(|(d, order, quick)| (!quick, !usual(d), *order, d.name.to_lowercase()));
        let choice = |(draft, _, quick): (StyleDraft, u32, bool)| {
            let (para, letters) = draft.look(f);
            StyleChoice { draft, para, letters, quick }
        };
        let styles: Arc<[StyleChoice]> = all.into_iter().map(choice).collect();
        *self.choices.borrow_mut() = Some((f.clone(), styles.clone()));
        styles
    }

    /// Gives the selection a style that is offered under this name.
    pub fn use_named(&mut self, name: &str) -> Result<(), Error> {
        let all = self.styles();
        let found = all.iter().find(|s| s.draft.name.eq_ignore_ascii_case(name));
        found.map_or(Ok(()), |s| self.use_style(&s.draft))
    }

    /// Gives the selection a style, which the document gets first when it is new.
    pub fn use_style(&mut self, style: &StyleDraft) -> Result<(), Error> {
        let parts = self.parts();
        let formats = self.layout().formats.clone();
        let id = style.id.clone();
        // Some words of a paragraph take on the look of the letters only.
        let few = self.any_selected() && parts.len() == 1 && !covers(&parts[0]);
        let link = id.as_deref().and_then(|i| formats.info(i)?.link.clone()).filter(|l| formats.info(l).is_some());
        match style.kind {
            StyleKind::Character => match id {
                Some(id) => self.format(&CharChange::Style(Some(id))),
                None => {
                    let id = self.keep(style)?;
                    self.format(&CharChange::Style(Some(id)))
                }
            },
            _ if few && link.is_some() => self.format(&CharChange::Style(link)),
            _ => self.dress(|e| {
                let id = match &id {
                    Some(id) => id.clone(),
                    None => e.keep_style(style)?,
                };
                put_on(e, &formats, &parts, &id)
            }),
        }
    }

    fn keep(&mut self, style: &StyleDraft) -> Result<Arc<str>, Error> {
        let mut id = None;
        self.dress(|e| e.keep_style(style).map(|i| id = Some(i)))?;
        Ok(id.expect("a style that is kept has an id"))
    }

    /// Whether another style than `except` is called this.
    pub fn style_exists(&self, name: &str, except: Option<&str>) -> bool {
        let same = |a: &str| a.trim().eq_ignore_ascii_case(name.trim());
        self.layout().formats.list.iter().any(|s| same(&s.name) && except != Some(&*s.id))
    }

    /// Puts a new or changed style into the document. With `put` the selected paragraphs get it.
    pub fn keep_style(&mut self, style: &StyleDraft, put: bool) -> Result<(), Error> {
        if style.name.trim().is_empty() {
            return Err(Error::NoName);
        }
        if self.style_exists(&style.name, style.id.as_deref()) {
            return Err(Error::Named(style.name.trim().into()));
        }
        let mut style = style.clone();
        style.name = style.name.trim().into();
        let parts = if put { self.parts() } else { vec![] };
        let formats = self.layout().formats.clone();
        self.dress(|e| {
            let id = e.keep_style(&style)?;
            put_on(e, &formats, &parts, &id)
        })
    }

    /// A style that looks like the start of the selection, to give a name and keep.
    pub fn new_style(&self) -> StyleDraft {
        let name = |n: &usize| !self.style_exists(&format!("Style {n}"), None);
        let name = (1..).find(name).expect("some number is free");
        let parts = self.parts();
        let (para, based) =
            parts.first().map_or_else(Default::default, |p| (p.para.props.clone(), Some(p.style.clone())));
        StyleDraft::new(&format!("Style {name}"), based.filter(|b| !b.is_empty()), &para, &self.first_letters())
    }

    pub(crate) fn first_letters(&self) -> Props {
        if !self.any_selected() {
            return self.typing();
        }
        self.parts().iter().find_map(|p| p.runs().next().map(|r| r.props.clone())).unwrap_or_default()
    }

    /// Changes a style so that it looks like the start of the selection. All that has it follows.
    pub fn match_named(&mut self, name: &str) -> Result<(), Error> {
        let all = self.styles();
        let found = all.iter().find(|s| s.draft.name.eq_ignore_ascii_case(name));
        let parts = self.parts();
        let (Some(first), Some(mut style)) = (parts.first(), found.map(|s| s.draft.clone())) else {
            return Ok(());
        };
        let id = style.id.clone();
        let letters = self.first_letters();
        match style.kind {
            StyleKind::Character => style.absorb(&Props::default(), &letters),
            _ => style.absorb(&first.para.props, &letters),
        }
        let formats = self.layout().formats.clone();
        let same: Vec<Part> = parts.into_iter().filter(|p| Some(&p.style) == id.as_ref()).collect();
        self.dress(|e| {
            let id = e.keep_style(&style)?;
            // What was set by hand is part of the style now.
            put_on(e, &formats, &same, &id)?;
            for p in &same {
                let gone = |k: &str, v: &str| letters.get(k) == Some(v) && k != "rStyle";
                e.restyle(p.para.id, p.range.clone(), |r| less(&r.props, gone))?;
            }
            Ok(())
        })
    }
}

/// Whether all the letters of a paragraph are selected.
pub(crate) fn covers(p: &Part) -> bool {
    let shown = || p.para.spans().filter(|(_, r)| shows(r));
    let (first, last) = (shown().next().map(|(at, _)| at), shown().last().map(|(at, r)| at + r.len));
    first.is_none_or(|a| p.range.start <= a) && last.is_none_or(|z| p.range.end >= z)
}

/// Properties without some of them.
fn less(p: &Props, gone: impl Fn(&str, &str) -> bool) -> Props {
    let keep = p.iter().filter(|(k, v)| !gone(k, v));
    keep.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Gives paragraphs a style in place of what was set by hand.
pub(crate) fn put_on(e: &mut Editor, formats: &Formats, parts: &[Part], id: &Arc<str>) -> write_doc::Result<()> {
    for p in parts {
        let now = &p.para.props;
        let new = formats.change_para(id, None, now, &ParaChange::Style(id.clone()));
        if new != *now {
            e.set_props(p.para.id, &new)?;
        }
        // What is no matter of looks, such as the language, stays.
        let looks = |props: &Props, k: &str| !formats.change_run(id, None, props, &CharChange::Clear).has(k);
        let most = common(&p.para);
        let gone = |r: &Props| less(r, |k, v| most.contains(&(k.to_string(), v.to_string())) && looks(r, k));
        e.restyle(p.para.id, 0..p.para.len(), |r| gone(&r.props))?;
        e.restyle_mark(p.para.id, |m| formats.change_run(id, None, m, &CharChange::Clear))?;
    }
    Ok(())
}

/// Whether this paragraph is the only one that is selected.
fn chosen_alone(s: &Session, id: NodeId) -> bool {
    !s.any_selected() && s.selection().head.para == id
}
