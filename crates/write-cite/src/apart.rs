//! Keeps cites apart that would look the same although they name different sources.
use crate::item::Name;
use crate::style::El;
use crate::writer::{Apart, Listed};
use std::collections::HashMap;

/// What a style does to keep cites apart.
pub(crate) struct Rules {
    given: bool,
    /// Every name is kept apart from the others, not only cites.
    everywhere: bool,
    /// Only the first name of a cite.
    primary: bool,
    /// Never more than the initials.
    initials: bool,
    names: bool,
    choice: bool,
    letter: bool,
}

impl Rules {
    pub fn of(citation: &El, has_choice: bool) -> Rules {
        let rule = citation.get("givenname-disambiguation-rule").unwrap_or("by-cite");
        Rules {
            given: citation.is_on("disambiguate-add-givenname"),
            everywhere: rule != "by-cite",
            primary: rule.starts_with("primary-name"),
            initials: rule.ends_with("-with-initials"),
            names: citation.is_on("disambiguate-add-names"),
            choice: has_choice,
            letter: citation.is_on("disambiguate-add-year-suffix"),
        }
    }

    fn any(&self) -> bool {
        self.given || self.names || self.choice || self.letter
    }

    fn most(&self) -> u8 {
        if self.initials { 1 } else { 2 }
    }
}

/// What a source looks like when it is cited, and the names in it.
pub(crate) type Look<'f> = dyn Fn(usize, &Apart) -> (String, Vec<Listed>) + 'f;
/// How a name looks at a step.
pub(crate) type NameLook<'f> = dyn Fn(&Name, u8) -> String + 'f;

struct Search<'f> {
    rules: Rules,
    look: &'f Look<'f>,
    name: &'f NameLook<'f>,
    apart: Vec<Apart>,
    /// The people that are named, by what their name looks like.
    known: HashMap<String, Vec<Name>>,
}

fn set(a: &mut Apart, list: usize, name: usize, step: u8) {
    if a.steps.len() <= list {
        a.steps.resize(list + 1, Vec::new());
    }
    if a.steps[list].len() <= name {
        a.steps[list].resize(name + 1, 0);
    }
    a.steps[list][name] = step;
}

impl Search<'_> {
    /// Divides a group into those that look the same.
    fn parts(&self, group: &[usize], apart: &[Apart]) -> Vec<Vec<usize>> {
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        for (n, a) in group.iter().zip(apart) {
            let said = (self.look)(*n, a).0;
            match out.iter_mut().find(|(s, _)| *s == said) {
                Some((_, g)) => g.push(*n),
                None => out.push((said, vec![*n])),
            }
        }
        out.into_iter().map(|(_, g)| g).collect()
    }

    /// Changes what tells the group apart, when that divides it.
    fn divides(&mut self, group: &[usize], change: impl Fn(usize, &mut Apart)) -> Option<Vec<Vec<usize>>> {
        let tried: Vec<Apart> = group
            .iter()
            .map(|n| {
                let mut a = self.apart[*n].clone();
                change(*n, &mut a);
                a
            })
            .collect();
        let parts = self.parts(group, &tried);
        if parts.len() < 2 {
            return None;
        }
        for (n, a) in group.iter().zip(tried) {
            self.apart[*n] = a;
        }
        Some(parts)
    }

    /// Tells more of the names from this place on, until the cites differ. Gives those that still look the same.
    fn by_given(&mut self, group: Vec<usize>, from: (usize, usize, u8)) -> Vec<Vec<usize>> {
        if group.len() < 2 {
            return Vec::new();
        }
        let (_, lists) = (self.look)(group[0], &self.apart[group[0]]);
        for (list, names) in lists.iter().enumerate().skip(from.0) {
            let first = if list == from.0 { from.1 } else { 0 };
            for name in first..names.shown {
                let least = if (list, name) == (from.0, from.1) { from.2 } else { 1 };
                for step in least..=self.rules.most() {
                    if let Some(parts) = self.divides(&group, |_, a| set(a, list, name, step)) {
                        return parts.into_iter().flat_map(|p| self.by_given(p, (list, name, step + 1))).collect();
                    }
                }
            }
        }
        vec![group]
    }

    /// Adds names one by one, until the cites differ.
    fn by_names(&mut self, group: Vec<usize>) -> Vec<Vec<usize>> {
        if group.len() < 2 {
            return Vec::new();
        }
        let lists: Vec<Vec<Listed>> = group.iter().map(|n| (self.look)(*n, &self.apart[*n]).1).collect();
        let shown = lists.iter().filter_map(|l| l.first()).map(|l| l.shown).max().unwrap_or(0);
        let most = lists.iter().filter_map(|l| l.first()).map(|l| l.names.len()).max().unwrap_or(0);
        for count in shown + 1..=most {
            if self.rules.given && self.rules.everywhere {
                // More people are named then, who have to differ too.
                for n in &group {
                    let a = Apart { more: count, ..self.apart[*n].clone() };
                    self.know(&(self.look)(*n, &a).1);
                }
                let steps: HashMap<usize, Apart> = group
                    .iter()
                    .map(|n| {
                        let mut a = Apart { more: count, ..self.apart[*n].clone() };
                        self.tell(&(self.look)(*n, &a).1, &mut a);
                        (*n, a)
                    })
                    .collect();
                if let Some(parts) = self.divides(&group, |n, a| *a = steps[&n].clone()) {
                    return parts.into_iter().flat_map(|p| self.by_names(p)).collect();
                }
                continue;
            }
            if let Some(parts) = self.divides(&group, |_, a| a.more = count) {
                return parts.into_iter().flat_map(|p| self.by_names(p)).collect();
            }
            if !self.rules.given {
                continue;
            }
            for step in 1..=self.rules.most() {
                let more = |_: usize, a: &mut Apart| {
                    a.more = count;
                    set(a, 0, count - 1, step);
                };
                if let Some(parts) = self.divides(&group, more) {
                    return parts.into_iter().flat_map(|p| self.by_names(p)).collect();
                }
            }
        }
        vec![group]
    }

    /// Has the style write one more of the parts that are only for telling cites apart.
    fn by_choice(&mut self, group: Vec<usize>, from: usize) -> Vec<Vec<usize>> {
        if group.len() < 2 {
            return Vec::new();
        }
        for count in from..=4 {
            if let Some(parts) = self.divides(&group, |_, a| a.choices = count) {
                return parts.into_iter().flat_map(|p| self.by_choice(p, count + 1)).collect();
            }
        }
        vec![group]
    }

    /// The names of a list that have to differ from all others.
    fn counted<'l>(&self, lists: &'l [Listed]) -> impl Iterator<Item = (usize, usize, &'l Name)> + use<'l> {
        let primary = self.rules.primary;
        let lists = lists.iter().enumerate().take(if primary { 1 } else { usize::MAX });
        lists.flat_map(move |(l, list)| {
            let shown = if primary { list.shown.min(1) } else { list.shown };
            list.names.iter().take(shown).enumerate().map(move |(n, name)| (l, n, name))
        })
    }

    fn know(&mut self, lists: &[Listed]) {
        for (_, _, n) in self.counted(lists) {
            let same = self.known.entry((self.name)(n, 0)).or_default();
            if !same.contains(n) {
                same.push(n.clone());
            }
        }
    }

    /// Tells so much of each name that no two people have the same one.
    fn tell(&self, lists: &[Listed], a: &mut Apart) {
        for (l, n, one) in self.counted(lists) {
            let Some(others) = self.known.get(&(self.name)(one, 0)).filter(|o| o.len() > 1) else { continue };
            let differs = |step: u8| {
                let own = (self.name)(one, step);
                others.iter().filter(|o| *o != one).all(|o| (self.name)(o, step) != own)
            };
            // When nothing tells them all apart, what tells some apart is of use.
            if let Some(step) = (1..=self.rules.most()).find(|k| differs(*k)) {
                set(a, l, n, step);
            }
        }
    }

    fn everywhere(&mut self) {
        let lists: Vec<Vec<Listed>> = (0..self.apart.len()).map(|n| (self.look)(n, &self.apart[n]).1).collect();
        self.known.clear();
        lists.iter().for_each(|l| self.know(l));
        for (n, l) in lists.iter().enumerate() {
            let mut a = self.apart[n].clone();
            self.tell(l, &mut a);
            self.apart[n] = a;
        }
    }
}

/// Finds out how to tell all of these sources apart. `sorted` are their places in the list, for the letters.
pub(crate) fn apart(count: usize, rules: Rules, look: &Look, name: &NameLook, sorted: &[usize]) -> Vec<Apart> {
    if !rules.any() || count == 0 {
        return vec![Apart::default(); count];
    }
    let known = HashMap::new();
    let mut s = Search { rules, look, name, apart: vec![Apart::default(); count], known };
    if s.rules.given && s.rules.everywhere {
        s.everywhere();
    }
    let all: Vec<usize> = (0..count).collect();
    let alike = s.parts(&all, &s.apart.clone());
    let mut left: Vec<Vec<usize>> = alike.into_iter().filter(|g| g.len() > 1).collect();
    if s.rules.given && !s.rules.everywhere {
        left = left.into_iter().flat_map(|g| s.by_given(g, (0, 0, 1))).collect();
    }
    if s.rules.names {
        left = left.into_iter().flat_map(|g| s.by_names(g)).collect();
        if s.rules.given && s.rules.everywhere {
            s.everywhere();
        }
    }
    if s.rules.choice {
        left = left.into_iter().flat_map(|g| s.by_choice(g, 1)).collect();
    }
    if s.rules.letter {
        for mut g in left {
            g.sort_by_key(|n| sorted[*n]);
            for (letter, n) in g.into_iter().enumerate() {
                s.apart[n].letter = Some(letter);
            }
        }
    }
    s.apart
}
