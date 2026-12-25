//! Lists: which level a paragraph is on and what its number reads.
use crate::{
    document::Snapshot,
    xml::{El, parse_fragment},
};
use std::{collections::HashMap, ops::Range, sync::Arc};

pub use crate::numbers::number;

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub start: i32,
    pub format: String,
    pub text: String,
    /// What follows the number: a tab, a space or nothing.
    pub suffix: Suffix,
    /// `left`, `center` or `right`, seen from the start of the first line.
    pub align: String,
    pub ppr: El,
    pub rpr: El,
    /// The paragraph style that goes with this level.
    pub(crate) style: Option<String>,
    pub(crate) restart: Option<usize>,
    pub(crate) legal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suffix {
    Tab,
    Space,
    Nothing,
}

/// The number or bullet in front of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    /// Where in the text the number itself is, without words and signs around it.
    number: Range<usize>,
    pub suffix: Suffix,
    pub align: String,
    pub bullet: bool,
    pub level: usize,
    pub(crate) rpr: El,
}

impl Label {
    /// The number itself, without words and signs around it: 1 for Chapter 1, and a for (a).
    pub fn number(&self) -> &str {
        &self.text[self.number.clone()]
    }
}

#[derive(Debug, Default)]
pub struct Numbering {
    abstracts: HashMap<String, Arc<[Option<Level>]>>,
    nums: HashMap<i32, Num>,
}

#[derive(Debug, PartialEq)]
struct Num {
    list: String,
    /// Levels that this use of the list restarts at a given number (NU-02).
    starts: HashMap<usize, i32>,
    /// Levels that this use of the list replaces.
    levels: HashMap<usize, Level>,
}

impl Numbering {
    pub(crate) fn new(snap: &Snapshot) -> Self {
        let sheet: Vec<El> = snap.numbering.entries.iter().filter_map(|(_, x)| parse_fragment(x).ok()).collect();
        let mut out = Numbering::default();
        let (mut links, mut homes) = (Vec::new(), HashMap::new());
        for e in sheet.iter().filter(|e| e.name == "w:abstractNum") {
            let Some(id) = e.attr("w:abstractNumId") else { continue };
            let mut levels: Vec<Option<Level>> = vec![None; 9];
            for l in e.els().filter(|l| l.name == "w:lvl") {
                if let Some(slot) = index(l).and_then(|i| levels.get_mut(i)) {
                    *slot = Some(level(l));
                }
            }
            if let Some(s) = e.get("w:numStyleLink").and_then(El::val) {
                links.push((id.to_string(), s.to_string()));
            }
            if let Some(s) = e.get("w:styleLink").and_then(El::val) {
                homes.insert(s.to_string(), id.to_string());
            }
            out.abstracts.insert(id.into(), levels.into());
        }
        // A list that only points at a list style takes its levels from the list behind that style.
        for (id, style) in links {
            if let Some(levels) = homes.get(&style).and_then(|h| out.abstracts.get(h)).cloned() {
                out.abstracts.insert(id, levels);
            }
        }
        for e in sheet.iter().filter(|e| e.name == "w:num") {
            let id = e.attr("w:numId").and_then(|v| v.parse().ok());
            let (Some(id), Some(list)) = (id, e.get("w:abstractNumId").and_then(El::val)) else { continue };
            let (mut starts, mut levels) = (HashMap::new(), HashMap::new());
            for o in e.els().filter(|o| o.name == "w:lvlOverride") {
                let Some(i) = index(o) else { continue };
                if let Some(s) = o.get("w:startOverride").and_then(|s| s.val()?.parse().ok()) {
                    starts.insert(i, s);
                }
                if let Some(l) = o.get("w:lvl") {
                    let mut l = level(l);
                    // Where it begins, and begins again, is for the list itself to say (NU-03).
                    if let Some(Some(of)) = out.abstracts.get(list).and_then(|all| all.get(i)) {
                        (l.start, l.restart) = (of.start, of.restart);
                    }
                    levels.insert(i, l);
                }
            }
            out.nums.insert(id, Num { list: list.into(), starts, levels });
        }
        out
    }

    /// The lists that are not what they were, those that are new and those that are gone.
    pub(crate) fn changed_since(&self, old: &Numbering) -> Vec<i32> {
        let differs = |id: &&i32| {
            let of = |n: &Self| n.nums.get(*id).map(|n| n.list.clone());
            let levels = |n: &Self| of(n).and_then(|l| n.abstracts.get(&l).cloned());
            self.nums.get(*id) != old.nums.get(*id) || levels(self) != levels(old)
        };
        let gone = old.nums.keys().filter(|id| !self.nums.contains_key(*id));
        self.nums.keys().filter(differs).chain(gone).copied().collect()
    }

    pub fn level(&self, num: i32, level: usize) -> Option<&Level> {
        let n = self.nums.get(&num)?;
        n.levels.get(&level).or_else(|| self.abstracts.get(&n.list)?.get(level)?.as_ref())
    }

    /// The abstract list behind a number id, which is what counting is shared by.
    pub fn list(&self, num: i32) -> Option<&str> {
        self.nums.get(&num).map(|n| n.list.as_str())
    }

    /// The list and level of a paragraph, from its own properties and those of its style.
    pub(crate) fn level_of(&self, own: Option<&El>, style: Option<&El>, style_id: &str) -> Option<(i32, usize)> {
        let num = |e: Option<&El>| e.and_then(|e| e.get("w:numId")?.val()?.parse::<i32>().ok());
        let lvl = |e: Option<&El>| e.and_then(|e| e.get("w:ilvl")?.val()?.parse::<usize>().ok());
        let id = num(own).or_else(|| num(style)).filter(|n| *n != 0 && self.nums.contains_key(n))?;
        let level = match (lvl(own), num(own)) {
            (Some(l), _) => l,
            (None, Some(_)) => 0,
            // A style belongs to the level that names it, whatever level it writes (NU-13).
            (None, None) => (0..9)
                .find(|l| self.level(id, *l).is_some_and(|v| v.style.as_deref() == Some(style_id)))
                .or(lvl(style))
                .unwrap_or(0),
        };
        (level < 9).then_some((id, level))
    }

    pub(crate) fn counters(&self) -> Counters<'_> {
        Counters { numbering: self, lists: HashMap::new(), used: HashMap::new() }
    }
}

fn index(e: &El) -> Option<usize> {
    e.attr("w:ilvl")?.parse().ok().filter(|i| *i < 9)
}

fn level(e: &El) -> Level {
    let val = |n: &str| e.get(n).and_then(El::val);
    Level {
        start: val("w:start").and_then(|v| v.parse().ok()).unwrap_or(0),
        format: val("w:numFmt").unwrap_or("decimal").into(),
        // Word has room for 31 characters. Every paragraph of the list gets a copy of this.
        text: val("w:lvlText").unwrap_or_default().chars().take(255).collect(),
        suffix: match val("w:suff") {
            Some("space") => Suffix::Space,
            Some("nothing") => Suffix::Nothing,
            _ => Suffix::Tab,
        },
        align: match val("w:lvlJc") {
            Some("right" | "end") => "right",
            Some("center") => "center",
            _ => "left",
        }
        .into(),
        ppr: e.get("w:pPr").cloned().unwrap_or_default(),
        rpr: e.get("w:rPr").cloned().unwrap_or_default(),
        style: val("w:pStyle").map(str::to_string),
        restart: val("w:lvlRestart").and_then(|v| v.parse().ok()),
        legal: crate::format::on(e.get("w:isLgl")).unwrap_or(false),
    }
}

/// Walks the paragraphs of a story and hands out their numbers.
pub(crate) struct Counters<'a> {
    numbering: &'a Numbering,
    /// Current value per level, for each abstract list. `None` until a level is used.
    lists: HashMap<&'a str, [Option<i32>; 9]>,
    used: HashMap<(i32, usize), ()>,
}

impl Counters<'_> {
    pub fn next(&mut self, num: i32, at: usize) -> Option<Label> {
        let n = self.numbering.nums.get(&num)?;
        let level = self.numbering.level(num, at)?;
        let values = self.lists.entry(n.list.as_str()).or_default();
        let first_use = self.used.insert((num, at), ()).is_none();
        values[at] = match (n.starts.get(&at), values[at]) {
            (Some(s), _) if first_use => Some(*s),
            (_, Some(v)) => Some(v.saturating_add(1)),
            (s, None) => Some(s.copied().unwrap_or_else(|| self.numbering.level(num, at).map_or(1, |l| l.start))),
        };
        // Levels above that were never shown still count as started.
        for (l, slot) in values.iter_mut().enumerate().take(at) {
            slot.get_or_insert_with(|| self.numbering.level(num, l).map_or(1, |l| l.start));
        }
        // Lower levels begin again, unless they ask to restart only after a higher one (NU-05, NU-06).
        for (l, slot) in values.iter_mut().enumerate().skip(at + 1) {
            let restart = self.numbering.level(num, l).and_then(|l| l.restart);
            if restart.is_none_or(|r| r != 0 && at < r) {
                *slot = None;
            }
        }
        let (text, number) = self.numbering.text(num, at, values, |_| true);
        Some(Label {
            text,
            number,
            suffix: level.suffix,
            align: level.align.clone(),
            bullet: level.format == "bullet",
            level: at,
            rpr: level.rpr.clone(),
        })
    }
}

impl Counters<'_> {
    /// The label of a level as it reads now without words and other signs that do not part numbers, and the
    /// highest level that it tells the number of.
    pub fn bare(&self, num: i32, at: usize) -> (String, usize) {
        let values = self.numbering.list(num).and_then(|l| self.lists.get(l)).copied().unwrap_or_default();
        let parts = |c: char| ".,:;-()[]{}/\\|".contains(c);
        let bullet = self.numbering.level(num, at).is_none_or(|l| l.format == "bullet");
        let text = if bullet { String::new() } else { self.numbering.text(num, at, &values, parts).0 };
        let told = self.numbering.level(num, at).and_then(|l| highest(&l.text));
        (text, told.unwrap_or(at).min(at))
    }
}

/// The highest level whose number is in a label, as the first one for `%1.%2`.
fn highest(text: &str) -> Option<usize> {
    let digit = |(i, _): (usize, &str)| text[i + 1..].chars().next()?.to_digit(10)?.checked_sub(1).map(|d| d as usize);
    text.match_indices('%').filter_map(digit).min()
}

impl Numbering {
    /// What a label says, and where the number in it is. `keep` tells which signs around numbers to keep.
    fn text(
        &self,
        num: i32,
        at: usize,
        values: &[Option<i32>; 9],
        keep: impl Fn(char) -> bool,
    ) -> (String, Range<usize>) {
        let Some(level) = self.level(num, at) else { return Default::default() };
        if level.format == "bullet" {
            return (level.text.clone(), 0..0);
        }
        let mut out = String::new();
        let mut place: Option<Range<usize>> = None;
        let mut chars = level.text.chars().peekable();
        while let Some(c) = chars.next() {
            let digit = chars.peek().and_then(|d| d.to_digit(10)).filter(|d| c == '%' && *d > 0);
            let Some(d) = digit else {
                out.extend(Some(c).filter(|c| keep(*c)));
                continue;
            };
            chars.next();
            let l = d as usize - 1;
            if l > at {
                // A level that is not reached yet voids the whole number (NU-07).
                return Default::default();
            }
            let format = self.level(num, l).map_or("decimal", |l| l.format.as_str());
            // Word keeps the zero in front, as in Section 1.01 (NU-09).
            let format = if level.legal && format != "decimalZero" { "decimal" } else { format };
            let from = place.map_or(out.len(), |p| p.start);
            out.push_str(&number(values[l].unwrap_or(0), format));
            place = Some(from..out.len());
        }
        (out, place.unwrap_or_default())
    }
}
