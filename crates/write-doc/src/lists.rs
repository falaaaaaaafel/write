//! Lists to choose from, and how they are written.
use crate::{
    Editor, Result,
    document::Snapshot,
    model::key_of,
    numbering::{Level, Numbering},
    order,
    xml::{El, Node},
};
use std::hash::{BuildHasher, Hasher, RandomState};

/// What stands in front of the paragraphs of a list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// A sign from a font.
    Bullet { font: String, sign: String },
    /// The number format as files name it, and the text with `%` where the number goes.
    Number { format: String, text: String },
    /// Levels that belong together, one of [`OUTLINES`].
    Outline(usize),
}

/// Bullets to choose from, by font and sign. The first is the usual one.
pub const BULLETS: [(&str, &str); 8] = [
    ("Symbol", "\u{F0B7}"),
    ("Courier New", "o"),
    ("Wingdings", "\u{F0A7}"),
    ("Wingdings", "\u{F076}"),
    ("Wingdings", "\u{F0D8}"),
    ("Wingdings", "\u{F0FC}"),
    ("Wingdings", "\u{F0E0}"),
    ("Calibri", "–"),
];

/// Numbers to choose from. The first is the usual one.
pub const NUMBERS: [(&str, &str); 7] = [
    ("decimal", "%."),
    ("decimal", "%)"),
    ("upperRoman", "%."),
    ("upperLetter", "%."),
    ("lowerLetter", "%)"),
    ("lowerLetter", "%."),
    ("lowerRoman", "%."),
];

/// Lists of several levels to choose from: the format and text of each level.
pub const OUTLINES: [[(&str, &str); 9]; 3] = [
    [
        ("decimal", "%1)"),
        ("lowerLetter", "%2)"),
        ("lowerRoman", "%3)"),
        ("decimal", "(%4)"),
        ("lowerLetter", "(%5)"),
        ("lowerRoman", "(%6)"),
        ("decimal", "%7."),
        ("lowerLetter", "%8."),
        ("lowerRoman", "%9."),
    ],
    [
        ("decimal", "%1."),
        ("decimal", "%1.%2."),
        ("decimal", "%1.%2.%3."),
        ("decimal", "%1.%2.%3.%4."),
        ("decimal", "%1.%2.%3.%4.%5."),
        ("decimal", "%1.%2.%3.%4.%5.%6."),
        ("decimal", "%1.%2.%3.%4.%5.%6.%7."),
        ("decimal", "%1.%2.%3.%4.%5.%6.%7.%8."),
        ("decimal", "%1.%2.%3.%4.%5.%6.%7.%8.%9."),
    ],
    [
        ("upperRoman", "%1."),
        ("upperLetter", "%2."),
        ("decimal", "%3."),
        ("lowerLetter", "%4)"),
        ("decimal", "(%5)"),
        ("lowerLetter", "(%6)"),
        ("lowerRoman", "(%7)"),
        ("lowerLetter", "(%8)"),
        ("lowerRoman", "(%9)"),
    ],
];

/// Indents of an outline whose numbers grow with each level, in twentieths of a point.
const STAIRS: [(u32, u32); 9] = [
    (360, 360),
    (792, 432),
    (1224, 504),
    (1728, 648),
    (2232, 792),
    (2736, 936),
    (3240, 1080),
    (3744, 1224),
    (4320, 1440),
];

/// What a paragraph says about the list that it is in.
pub fn list_props(num: i32, level: usize) -> String {
    format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr>")
}

/// Word takes lists with the same number here for the same list.
pub(crate) fn new_id() -> String {
    format!("{:08X}", RandomState::new().build_hasher().finish() as u32)
}

impl ListKind {
    pub fn bullet(n: usize) -> ListKind {
        ListKind::Bullet { font: BULLETS[n].0.into(), sign: BULLETS[n].1.into() }
    }
    pub fn number(n: usize) -> ListKind {
        ListKind::Number { format: NUMBERS[n].0.into(), text: NUMBERS[n].1.into() }
    }

    /// Font, format, text and indent of a level when `at` is the one this kind was chosen for.
    fn level(&self, l: usize, at: usize) -> (Option<&str>, &str, String, (u32, u32)) {
        let steps = (720 * (l as u32 + 1), 360);
        let numbered = |t: &str| t.replace('%', &format!("%{}", l + 1));
        match self {
            ListKind::Bullet { font, sign } if l == at => (Some(font), "bullet", sign.clone(), steps),
            ListKind::Bullet { .. } => {
                let (font, sign) = BULLETS[l % 3];
                (Some(font), "bullet", sign.into(), steps)
            }
            ListKind::Number { format, text } if l == at => (None, format, numbered(text), steps),
            ListKind::Number { .. } => (None, ["decimal", "lowerLetter", "lowerRoman"][l % 3], numbered("%."), steps),
            ListKind::Outline(n) => {
                let (format, text) = OUTLINES[*n][l];
                (None, format, text.into(), if *n == 1 { STAIRS[l] } else { (360 * (l as u32 + 1), 360) })
            }
        }
    }

    /// The definition of a list of this kind.
    fn define(&self, id: i64, at: usize) -> El {
        let val = |name: &str, v: &str| El::new(name).with("w:val", v);
        let kind = if matches!(self, ListKind::Outline(_)) { "multilevel" } else { "hybridMultilevel" };
        let mut e = El::new("w:abstractNum")
            .with("w:abstractNumId", id)
            .child(val("w:nsid", &new_id()))
            .child(val("w:multiLevelType", kind));
        for l in 0..9 {
            let (font, format, text, (left, hanging)) = self.level(l, at);
            let ind = El::new("w:ind").with("w:left", left).with("w:hanging", hanging);
            let mut level = El::new("w:lvl")
                .with("w:ilvl", l)
                .child(val("w:start", "1"))
                .child(val("w:numFmt", format))
                .child(val("w:lvlText", &text))
                .child(val("w:lvlJc", "left"))
                .child(El::new("w:pPr").child(ind));
            if let Some(f) = font {
                let fonts = El::new("w:rFonts").with("w:ascii", f).with("w:hAnsi", f).with("w:hint", "default");
                level = level.child(El::new("w:rPr").child(fonts));
            }
            e = e.child(level);
        }
        e
    }
}

impl Numbering {
    /// What kind of list a level belongs to.
    pub fn kind(&self, num: i32, at: usize) -> Option<ListKind> {
        let level = self.level(num, at)?;
        if level.format == "bullet" {
            let font = level.rpr.get("w:rFonts").and_then(|f| f.attr("w:ascii")).unwrap_or_default();
            return Some(ListKind::Bullet { font: font.into(), sign: level.text.clone() });
        }
        let same = |l: Option<&Level>, o: &(&str, &str)| l.is_some_and(|l| (l.format.as_str(), l.text.as_str()) == *o);
        let outline = |o: &[(&str, &str); 9]| o.iter().enumerate().all(|(i, o)| same(self.level(num, i), o));
        if let Some(n) = OUTLINES.iter().position(outline) {
            return Some(ListKind::Outline(n));
        }
        let text = level.text.replace(&format!("%{}", at + 1), "%");
        Some(ListKind::Number { format: level.format.clone(), text })
    }
}

/// The number after `prefix` in the keys of a sheet, one higher than any there is.
pub(crate) fn free_number<'a>(keys: impl Iterator<Item = &'a str>, prefix: &str) -> i64 {
    keys.filter_map(|k| k.strip_prefix(prefix)?.trim_end_matches('+').parse::<i64>().ok()).max().map_or(1, |n| n + 1)
}

pub(crate) fn free(snap: &Snapshot, prefix: &str) -> i64 {
    free_number(snap.numbering.keys(), prefix)
}

impl Editor<'_> {
    /// Makes a list in which level `at` is of this kind, and returns its number. One list for each
    /// edit: a second would get the same number.
    pub fn new_list(&mut self, kind: &ListKind, at: usize) -> Result<i32> {
        let (id, num) = (free(self.snapshot(), "abstractNum:"), free(self.snapshot(), "num:"));
        self.define("numbering", &format!("abstractNum:{id}"), Some(&kind.define(id, at).to_string()))?;
        let e = El::new("w:num").with("w:numId", num).child(El::new("w:abstractNumId").with("w:val", id));
        self.define("numbering", &format!("num:{num}"), Some(&e.to_string()))?;
        Ok(num as i32)
    }

    /// Makes a list like `num` in which level `at` is of this kind, and returns its number.
    pub fn vary_list(&mut self, num: i32, at: usize, kind: &ListKind) -> Result<i32> {
        let get = |key: String| self.snapshot().numbering.get(&key);
        let old = get(format!("num:{num}")).and_then(|n| {
            let id = n.get("w:abstractNumId")?.val()?.to_string();
            Some((n, get(format!("abstractNum:{id}"))?))
        });
        let level = |e: &El| e.name == "w:lvl" && e.attr("w:ilvl") == Some(&at.to_string());
        let Some((mut n, mut a)) = old.filter(|(_, a)| !matches!(kind, ListKind::Outline(_)) && a.els().any(level))
        else {
            return self.new_list(kind, at);
        };
        let (id, to) = (free(self.snapshot(), "abstractNum:"), free(self.snapshot(), "num:"));
        let new = kind.define(id, at);
        a.set("w:abstractNumId", id);
        a.unset("w15:restartNumberingAfterBreak");
        a.kids.retain(|k| !matches!(k, Node::El(k) if matches!(k.name.as_str(), "w:tmpl" | "w:name" | "w:styleLink")));
        for e in a.els_mut().filter(|e| e.name == "w:nsid") {
            e.set("w:val", new.get("w:nsid").and_then(El::val).unwrap_or_default());
        }
        for l in a.els_mut().filter(|l| level(l)) {
            let mut to = new.els().find(|e| level(e)).expect("there are nine levels").clone();
            // The number changes, but not where it stands or which style it goes with.
            for keep in ["w:start", "w:pStyle", "w:pPr"] {
                if let Some(old) = l.get(keep) {
                    to.kids.retain(|k| !matches!(k, Node::El(k) if k.name == keep));
                    to.kids.push(Node::El(old.clone()));
                }
            }
            to.kids.sort_by_key(|k| match k {
                Node::El(k) => order::rank(order::LVL, &key_of(&k.name)),
                Node::Text(_) => 0,
            });
            *l = to;
        }
        n.set("w:numId", to);
        n.unset("w16cid:durableId");
        n.kids.retain(
            |k| !matches!(k, Node::El(o) if o.attr("w:ilvl") == Some(&at.to_string()) && o.get("w:lvl").is_some()),
        );
        if let Some(e) = n.get_mut("w:abstractNumId") {
            e.set("w:val", id);
        }
        self.define("numbering", &format!("abstractNum:{id}"), Some(&a.to_string()))?;
        self.define("numbering", &format!("num:{to}"), Some(&n.to_string()))?;
        Ok(to as i32)
    }

    /// Makes a list that looks like `num` but whose level `at` begins at `start`.
    pub fn restart_list(&mut self, num: i32, at: usize, start: i32) -> Result<i32> {
        let old = self.snapshot().numbering.get(&format!("num:{num}"));
        let mut e = old.ok_or_else(|| crate::Error::Edit("the list no longer exists".into()))?;
        let id = free(self.snapshot(), "num:");
        e.set("w:numId", id);
        e.unset("w16cid:durableId");
        let begin = El::new("w:startOverride").with("w:val", start);
        let mine = |o: &El| o.name == "w:lvlOverride" && o.attr("w:ilvl") == Some(&at.to_string());
        if !e.els().any(mine) {
            e = e.child(El::new("w:lvlOverride").with("w:ilvl", at));
        }
        for o in e.els_mut().filter(|o| mine(o)) {
            o.kids.retain(|k| !matches!(k, Node::El(k) if k.name == "w:startOverride"));
            o.kids.insert(0, Node::El(begin.clone()));
        }
        self.define("numbering", &format!("num:{id}"), Some(&e.to_string()))?;
        Ok(id as i32)
    }
}
