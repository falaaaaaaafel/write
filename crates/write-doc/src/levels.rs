//! Lists of which each level is set, and chapter numbers: lists whose levels go with heading styles.
use crate::{
    Editor, Result, StyleDraft,
    change::twentieths,
    document::Snapshot,
    format::{Formats, StyleKind},
    lists::{free, list_props, new_id},
    numbering::{Level, Suffix},
    order,
    xml::{El, Node},
};
use std::sync::Arc;

/// One level of a list that is being made or changed.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelDraft {
    /// The name of the style whose paragraphs are at this level.
    pub style: Option<String>,
    /// How the number reads, as files name it.
    pub format: String,
    /// What stands in front of the text. `%1` to `%9` are the numbers of the levels.
    pub text: String,
    pub start: i32,
    /// It begins anew after a level with a number up to this one, where the first level is 1. With 0
    /// it never does.
    pub restart: usize,
    /// Whether the numbers of other levels read as plain digits here.
    pub legal: bool,
    /// What stands between the number and the text.
    pub follow: Suffix,
    /// `left`, `center` or `right`: which part of the number stands at `at`.
    pub align: String,
    /// The place of the number and of the text after the first line, in points.
    pub at: f32,
    pub text_at: f32,
}

pub type Levels = [LevelDraft; 9];

/// The number of a list, unless it is a new one, and its levels.
pub type ListDraft = (Option<i32>, Levels);

/// A level of a scheme for chapter numbers. Distances are in twentieths of a point.
#[derive(Clone, Copy)]
struct Row {
    format: &'static str,
    text: &'static str,
    text_at: u16,
    /// How much further left the number stands.
    hanging: u16,
    /// Whether that is where the number ends.
    ends: bool,
    legal: bool,
    space: bool,
}

const fn row(format: &'static str, text: &'static str, text_at: u16, hanging: u16) -> Row {
    Row { format, text, text_at, hanging, ends: false, legal: false, space: false }
}

const DIGITS: [Row; 9] = [
    row("decimal", "%1", 432, 432),
    row("decimal", "%1.%2", 576, 576),
    row("decimal", "%1.%2.%3", 720, 720),
    row("decimal", "%1.%2.%3.%4", 864, 864),
    row("decimal", "%1.%2.%3.%4.%5", 1008, 1008),
    row("decimal", "%1.%2.%3.%4.%5.%6", 1152, 1152),
    row("decimal", "%1.%2.%3.%4.%5.%6.%7", 1296, 1296),
    row("decimal", "%1.%2.%3.%4.%5.%6.%7.%8", 1440, 1440),
    row("decimal", "%1.%2.%3.%4.%5.%6.%7.%8.%9", 1584, 1584),
];

const ARTICLES: [Row; 9] = [
    row("upperRoman", "Article %1.", 0, 0),
    Row { legal: true, ..row("decimalZero", "Section %1.%2", 0, 0) },
    row("lowerLetter", "(%3)", 720, 432),
    Row { ends: true, ..row("lowerRoman", "(%4)", 864, 144) },
    row("decimal", "%5)", 1008, 432),
    row("lowerLetter", "%6)", 1152, 432),
    Row { ends: true, ..row("lowerRoman", "%7)", 1296, 288) },
    row("lowerLetter", "%8.", 1440, 432),
    Row { ends: true, ..row("lowerRoman", "%9.", 1584, 144) },
];

const ROMANS: [Row; 9] = [
    row("upperRoman", "%1.", 0, 0),
    row("upperLetter", "%2.", 720, 0),
    row("decimal", "%3.", 1440, 0),
    row("lowerLetter", "%4)", 2160, 0),
    row("decimal", "(%5)", 2880, 0),
    row("lowerLetter", "(%6)", 3600, 0),
    row("lowerRoman", "(%7)", 4320, 0),
    row("lowerLetter", "(%8)", 5040, 0),
    row("lowerRoman", "(%9)", 5760, 0),
];

/// Below a chapter in the way of many Indonesian theses.
const LETTERS: [Row; 9] = [
    Row { space: true, ..row("upperRoman", "BAB %1", 0, 0) },
    row("upperLetter", "%2.", 360, 360),
    row("decimal", "%3.", 360, 360),
    row("lowerLetter", "%4.", 360, 360),
    row("decimal", "%5)", 360, 360),
    row("lowerLetter", "%6)", 360, 360),
    row("decimal", "(%7)", 432, 432),
    row("lowerLetter", "(%8)", 432, 432),
    row("lowerRoman", "(%9)", 432, 432),
];

/// How many schemes for chapter numbers there are to choose from.
pub const CHAPTERS: usize = 6;

/// A scheme for chapter numbers, in which every level goes with the heading of that level.
pub fn chapters(n: usize) -> Levels {
    // Below a chapter with a word in front, the number of the chapter reads as digits.
    let named = |format, text| {
        let mut rows = DIGITS.map(|r| Row { legal: format != "decimal", ..r });
        rows[0] = Row { space: true, ..row(format, text, 0, 0) };
        rows
    };
    let rows = match n {
        0 => DIGITS,
        1 => named("decimal", "Chapter %1"),
        2 => named("upperRoman", "BAB %1"),
        3 => LETTERS,
        4 => ARTICLES,
        _ => ROMANS,
    };
    std::array::from_fn(|l| {
        let r = &rows[l];
        LevelDraft {
            style: Some(format!("heading {}", l + 1)),
            format: r.format.into(),
            text: r.text.into(),
            start: 1,
            restart: l,
            legal: r.legal,
            follow: if r.space { Suffix::Space } else { Suffix::Tab },
            align: if r.ends { "right" } else { "left" }.into(),
            at: (f32::from(r.text_at) - f32::from(r.hanging)) / 20.0,
            text_at: f32::from(r.text_at) / 20.0,
        }
    })
}

impl LevelDraft {
    fn of(l: usize, level: &Level, f: &Formats) -> LevelDraft {
        let ind = level.ppr.get("w:ind");
        let of = |name: &str| ind.and_then(|e| e.attr(name)?.parse::<f32>().ok());
        let left = of("w:left").or_else(|| of("w:start")).unwrap_or(0.0);
        let first = of("w:hanging").map(|h| -h).or_else(|| of("w:firstLine")).unwrap_or(0.0);
        LevelDraft {
            style: level.style.as_deref().and_then(|s| f.info(s)).map(|s| usual_name(&s.name)),
            format: level.format.clone(),
            text: level.text.clone(),
            start: level.start,
            restart: level.restart.unwrap_or(l).min(l),
            legal: level.legal,
            follow: level.suffix,
            align: level.align.clone(),
            at: (left + first) / 20.0,
            text_at: left / 20.0,
        }
    }

    /// A level that a list does not have.
    fn none(l: usize) -> LevelDraft {
        let at = 18.0 * l as f32;
        LevelDraft {
            style: None,
            format: "none".into(),
            text: String::new(),
            start: 1,
            restart: l,
            legal: false,
            follow: Suffix::Nothing,
            align: "left".into(),
            at,
            text_at: at,
        }
    }

    /// Whether the number of a chapter is part of what stands in front of the text at level `l`.
    pub fn tells_heading(&self, l: usize, all: &Levels) -> bool {
        let named = |n: usize| self.text.contains(&format!("%{}", n + 1));
        (0..l).any(|n| all[n].is_heading() && named(n))
    }

    /// Whether this is the level of one of the headings.
    pub fn is_heading(&self) -> bool {
        self.style.as_ref().is_some_and(|s| s.starts_with(HEADING))
    }

    /// Writes where the numbers begin, and begin again.
    fn write_start(&self, l: usize, old: Option<&LevelDraft>, e: &mut El) {
        if old.is_none_or(|o| o.start != self.start) {
            put(e, "w:start", Some(&self.start.to_string()));
        }
        if old.is_none_or(|o| o.restart != self.restart) {
            put(e, "w:lvlRestart", (self.restart != l).then_some(&*self.restart.to_string()));
        }
    }

    /// Writes into the definition of a level what is not as in `old` any more.
    fn write(&self, l: usize, old: Option<&LevelDraft>, style: Option<&str>, e: &mut El) {
        let differs = |f: fn(&LevelDraft, &LevelDraft) -> bool| old.is_none_or(|o| f(o, self));
        self.write_start(l, old, e);
        if differs(|o, n| o.format != n.format) {
            put(e, "w:numFmt", Some(&self.format));
        }
        put(e, "w:pStyle", style);
        if differs(|o, n| o.legal != n.legal) {
            order::replace(e, "w:isLgl", self.legal.then(|| El::new("w:isLgl")), order::LVL);
        }
        if differs(|o, n| o.follow != n.follow) {
            let follow = match self.follow {
                Suffix::Tab => None,
                Suffix::Space => Some("space"),
                Suffix::Nothing => Some("nothing"),
            };
            put(e, "w:suff", follow);
        }
        if differs(|o, n| o.text != n.text) {
            put(e, "w:lvlText", Some(&self.text));
        }
        if differs(|o, n| o.align != n.align) {
            put(e, "w:lvlJc", Some(&self.align));
        }
        if differs(|o, n| (o.at, o.text_at) != (n.at, n.text_at)) {
            let first = self.at - self.text_at;
            let side = if first < 0.0 { "w:hanging" } else { "w:firstLine" };
            let mut ind = e.path(&["w:pPr", "w:ind"]).cloned().unwrap_or_else(|| El::new("w:ind"));
            // What stands at the other end of the line has nothing to do with it.
            ind.attrs.retain(|(name, _)| ["w:right", "w:end"].iter().any(|s| name.starts_with(s)));
            let ind = ind.with("w:left", twentieths(self.text_at)).with(side, twentieths(first.abs()));
            let mut ppr = e.get("w:pPr").cloned().unwrap_or_else(|| El::new("w:pPr"));
            // The tab after the number was measured from where it stood.
            order::replace(&mut ppr, "w:tabs", None, order::PPR);
            order::replace(&mut ppr, "w:ind", Some(ind), order::PPR);
            order::replace(e, "w:pPr", Some(ppr), order::LVL);
        }
        if old.is_some_and(|o| o.format == "bullet") && self.format != "bullet" {
            // The font was that of the sign, and a picture can stand in its place.
            put(e, "w:lvlPicBulletId", None);
            e.els_mut().filter(|k| k.name == "w:rPr").for_each(|r| order::replace(r, "w:rFonts", None, order::RPR));
        }
    }
}

const HEADING: &str = "heading ";

/// The name of a style, with those of headings in the case that Word uses.
fn usual_name(name: &str) -> String {
    let small = name.to_ascii_lowercase();
    if small.starts_with(HEADING) { small } else { name.into() }
}

fn put(e: &mut El, name: &str, v: Option<&str>) {
    order::replace(e, name, v.map(|v| El::new(name).with("w:val", v)), order::LVL);
}

impl Formats {
    /// The levels of a list, to change them.
    pub fn levels(&self, num: i32) -> Option<Levels> {
        self.numbering.list(num)?;
        let level =
            |l| self.numbering.level(num, l).map_or_else(|| LevelDraft::none(l), |v| LevelDraft::of(l, v, self));
        let mut all: Levels = std::array::from_fn(level);
        // A heading can have a level that does not know of it.
        for n in 0..9 {
            let name = format!("{HEADING}{}", n + 1);
            if let Some((_, l)) = self.list_of_heading(n).filter(|h| h.0 == num)
                && all[l].style.is_none()
                && !all.iter().any(|d| d.style.as_ref() == Some(&name))
            {
                all[l].style = Some(name);
            }
        }
        Some(all)
    }

    /// The lists that number the headings, that of the first heading first. Mostly there is one.
    pub fn chapter_lists(&self) -> Vec<i32> {
        let mut out: Vec<i32> = Vec::new();
        (0..9).filter_map(|n| Some(self.list_of_heading(n)?.0)).for_each(|n| {
            if !out.contains(&n) {
                out.push(n)
            }
        });
        out
    }

    /// The list and level that number the headings of a level through their style.
    pub fn list_of_heading(&self, level: usize) -> Option<(i32, usize)> {
        self.list_of_style(&self.named(&format!("heading {}", level + 1))?.id)
    }
}

/// The definition behind a list. Some only point at a list style, which has it.
fn home(snap: &Snapshot, num: i32) -> Option<(String, El)> {
    let e = snap.numbering.get(&format!("num:{num}"))?;
    let id = e.get("w:abstractNumId")?.val()?.to_string();
    let list = snap.numbering.get(&format!("abstractNum:{id}"))?;
    let Some(link) = list.get("w:numStyleLink").and_then(El::val) else { return Some((id, list)) };
    let keys = snap.numbering.keys().filter_map(|k| k.strip_prefix("abstractNum:"));
    let mut all = keys.filter_map(|id| Some((id.to_string(), snap.numbering.get(&format!("abstractNum:{id}"))?)));
    all.find(|(_, e)| e.get("w:styleLink").and_then(El::val) == Some(link)).or(Some((id, list)))
}

fn at_level(e: &El, l: usize) -> bool {
    e.attr("w:ilvl").and_then(|v| v.parse().ok()) == Some(l)
}

/// What a style says about its list. The first level goes without saying there.
fn style_list(num: i32, level: usize) -> String {
    let xml = list_props(num, level);
    if level > 0 { xml } else { xml.replace("<w:ilvl w:val=\"0\"/>", "") }
}

/// The document as it would be with other definitions.
struct Plan {
    snap: Snapshot,
    /// Sheet and key of what is new, in the order in which it came.
    new: Vec<(&'static str, String)>,
}

impl Plan {
    fn of(snap: &Snapshot, lists: &[ListDraft]) -> Result<(Plan, Vec<i32>)> {
        let mut plan = Plan { snap: snap.clone(), new: Vec::new() };
        let nums = lists.iter().map(|(num, levels)| plan.keep_levels(*num, levels)).collect::<Result<_>>()?;
        Ok((plan, nums))
    }

    fn define(&mut self, sheet: &'static str, key: String, xml: String) {
        let all = if sheet == "styles" { &mut self.snap.styles } else { &mut self.snap.numbering };
        Arc::make_mut(all).set(&key, &xml);
        if !self.new.iter().any(|(s, k)| *s == sheet && *k == key) {
            self.new.push((sheet, key));
        }
    }

    fn keep_style(&mut self, d: &StyleDraft) -> Result<Arc<str>> {
        let (id, xml) = d.define(&self.snap)?;
        self.define("styles", format!("style:{id}"), xml);
        Ok(id)
    }

    /// Tells the styles which list and level they have, and returns the style of each level by id.
    fn link(&mut self, f: &Formats, num: i32, old: Option<&Levels>, new: &Levels) -> Result<[Option<Arc<str>>; 9]> {
        let mut ids: [Option<Arc<str>>; 9] = Default::default();
        for (l, name) in new.iter().enumerate().filter_map(|(l, d)| Some((l, d.style.as_deref()?))) {
            let own = f.named(name).filter(|s| s.kind == StyleKind::Paragraph);
            let draft = match own {
                Some(s) => StyleDraft::of(&self.snap, &s.id),
                None => StyleDraft::usual(f, name).filter(|d| d.kind == StyleKind::Paragraph),
            };
            let Some(mut d) = draft.filter(|d| d.id.is_none() || !ids.contains(&d.id)) else { continue };
            // While the text stands where it did, what the style itself says about that stays.
            let place = |d: &LevelDraft| (d.style.clone(), d.at, d.text_at);
            let as_before = old.is_some_and(|o| place(&o[l]) == place(&new[l]));
            let linked =
                d.para.el("numPr").is_some_and(|e| e.get("w:numId").and_then(El::val) == Some(&num.to_string()));
            let id = match &d.id {
                Some(id) if as_before && linked => id.clone(),
                _ => {
                    // Where the number and the text stand is for the list to say.
                    d.para = d.para.with("numPr", Some(&style_list(num, l))).with("ind", None);
                    self.keep_style(&d)?
                }
            };
            ids[l] = Some(id);
        }
        self.unlink(f, old, &ids)?;
        Ok(ids)
    }

    /// Takes the number from the styles that lost their level, and from headings and the title of the contents
    /// when they would now have that of a style they are based on.
    fn unlink(&mut self, f: &Formats, old: Option<&Levels>, ids: &[Option<Arc<str>>; 9]) -> Result<()> {
        let lost: Vec<String> = old.into_iter().flatten().filter_map(|l| l.style.clone()).collect();
        let headings = (1..=9).map(|n| format!("{HEADING}{n}")).filter(|n| !lost.contains(n));
        // The title of a table of contents looks like a chapter and is none.
        let contents = f.named("TOC Heading").filter(|s| f.list_of_style(&s.id).is_none()).map(|s| s.name.clone());
        let all: Vec<(String, bool)> =
            lost.iter().map(|n| (n.clone(), true)).chain(headings.chain(contents).map(|n| (n, false))).collect();
        for (name, had) in all {
            let Some(s) = f.named(&name).filter(|s| !ids.iter().flatten().any(|id| *id == s.id)) else { continue };
            let Some(mut d) = StyleDraft::of(&self.snap, &s.id) else { continue };
            if !had && d.para.has("numPr") {
                continue;
            }
            let without = d.para.with("numPr", None);
            let new = if self.numbered_above(&d) { without.with("numPr", Some(&style_list(0, 0))) } else { without };
            if new != d.para {
                d.para = new;
                self.keep_style(&d)?;
            }
        }
        Ok(())
    }

    /// Whether a style gets a number from one that it is based on.
    fn numbered_above(&self, d: &StyleDraft) -> bool {
        let mut at = d.based_on.clone();
        for _ in 0..64 {
            let Some(e) = at.and_then(|id| self.snap.styles.get(&format!("style:{id}"))) else { return false };
            let num = e.get("w:pPr").and_then(|p| p.get("w:numPr")?.get("w:numId")?.val()?.parse::<i32>().ok());
            if let Some(num) = num {
                return num != 0;
            }
            at = e.get("w:basedOn").and_then(El::val).map(Arc::from);
        }
        false
    }

    /// Gives one list its levels.
    fn keep_levels(&mut self, num: Option<i32>, levels: &Levels) -> Result<i32> {
        let f = Formats::new(&self.snap);
        let found = num.and_then(|n| Some((n, f.levels(n)?, home(&self.snap, n)?)));
        let old = found.as_ref().map(|(_, old, _)| old.clone());
        let (num, id, mut list) = match found {
            Some((n, _, (id, e))) => (n, id, e),
            None => {
                let id = free(&self.snap, "abstractNum:");
                let val = |name: &str, v: &str| El::new(name).with("w:val", v);
                let list = El::new("w:abstractNum")
                    .with("w:abstractNumId", id)
                    .child(val("w:nsid", &new_id()))
                    .child(val("w:multiLevelType", "multilevel"));
                (free(&self.snap, "num:") as i32, id.to_string(), list)
            }
        };

        let ids = self.link(&f, num, old.as_ref(), levels)?;
        let mut own = self.snap.numbering.get(&format!("num:{num}")).unwrap_or_else(|| {
            El::new("w:num").with("w:numId", num).child(El::new("w:abstractNumId").with("w:val", &id))
        });
        for l in 0..9 {
            let style = ids[l].as_deref();
            let was = old.as_ref().map(|o| &o[l]);
            // A level that only this list has changes there, and the others keep theirs.
            let levels_own = own.els_mut().filter(|o| o.name == "w:lvlOverride" && at_level(o, l));
            if let Some(e) = levels_own.flat_map(El::els_mut).find(|e| e.name == "w:lvl") {
                levels[l].write(l, was, style, e);
                let shared = list.els_mut().filter(|e| e.name == "w:lvl" && at_level(e, l));
                shared.for_each(|e| levels[l].write_start(l, was, e));
            } else if list.els().any(|e| e.name == "w:lvl" && at_level(e, l)) {
                let same = list.els_mut().filter(|e| e.name == "w:lvl" && at_level(e, l));
                same.for_each(|e| levels[l].write(l, was, style, e));
            } else if was != Some(&levels[l]) {
                let mut e = El::new("w:lvl").with("w:ilvl", l);
                levels[l].write(l, None, style, &mut e);
                list = list.child(e);
            }
            // A number to begin with that this use of the list has of its own must not hide a new one.
            if was.is_some_and(|w| w.start != levels[l].start) {
                let begins = |k: &Node| matches!(k, Node::El(k) if k.name == "w:startOverride");
                own.els_mut()
                    .filter(|o| o.name == "w:lvlOverride" && at_level(o, l))
                    .for_each(|o| o.kids.retain(|k| !begins(k)));
            }
        }
        list.els_mut().filter(|e| e.name == "w:multiLevelType").for_each(|e| e.set("w:val", "multilevel"));
        // It is no longer the scheme of Word that it was made from.
        order::replace(&mut list, "w:tmpl", None, order::LVL);
        own.kids.retain(|k| !matches!(k, Node::El(k) if k.name == "w:lvlOverride" && k.els().next().is_none()));

        // A style belongs to one list only.
        let mine = |k: &El| k.name == "w:pStyle" && ids.iter().flatten().any(|id| k.val() == Some(id));
        let keys: Vec<String> = self.snap.numbering.keys().map(String::from).collect();
        for key in keys.into_iter().filter(|k| k.starts_with("abstractNum:")) {
            let Some(mut other) = self.snap.numbering.get(&key) else { continue };
            if key != format!("abstractNum:{id}") && other.els().any(|l| l.els().any(mine)) {
                other.els_mut().for_each(|l| l.kids.retain(|k| !matches!(k, Node::El(k) if mine(k))));
                self.define("numbering", key, other.to_string());
            }
        }
        self.define("numbering", format!("abstractNum:{id}"), list.to_string());
        self.define("numbering", format!("num:{num}"), own.to_string());
        Ok(num)
    }
}

impl Snapshot {
    /// The document as it would be after [`Editor::keep_levels`], and the numbers of the lists.
    pub fn with_levels(&self, lists: &[ListDraft]) -> Result<(Snapshot, Vec<i32>)> {
        let (plan, nums) = Plan::of(self, lists)?;
        Ok((plan.snap, nums))
    }
}

impl Editor<'_> {
    /// Gives lists these levels, or makes new ones, and links each level with its style. A style that
    /// loses its level has no number any more. Returns the numbers of the lists.
    pub fn keep_levels(&mut self, lists: &[ListDraft]) -> Result<Vec<i32>> {
        let (plan, nums) = Plan::of(self.snapshot(), lists)?;
        for (sheet, key) in plan.new {
            let all = if sheet == "styles" { &plan.snap.styles } else { &plan.snap.numbering };
            self.define(sheet, &key, all.xml(&key))?;
        }
        Ok(nums)
    }
}
