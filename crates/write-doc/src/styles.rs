//! Making and changing styles.
use crate::{
    CharChange, Editor, ParaChange, Result,
    document::Snapshot,
    edit::props_of,
    format::*,
    model::{Props, key_of},
    order, template,
    xml::{El, Node, parse_fragment},
};
use std::sync::Arc;

/// A style that is being made or changed. The document only knows of it once it is kept.
#[derive(Clone, Debug)]
pub struct StyleDraft {
    pub name: String,
    pub kind: StyleKind,
    /// The style, by id, that says what this one leaves out.
    pub based_on: Option<Arc<str>>,
    /// The style, by id, of the paragraph after one with this style.
    pub next: Option<Arc<str>>,
    /// What it says itself about paragraphs and about letters.
    pub para: Props,
    pub run: Props,
    /// The style it changes, or none when it is new.
    pub id: Option<Arc<str>>,
    /// The definition as it was, with everything that Write does not change.
    source: El,
}

/// The order that the standard prescribes for the parts of a style.
const ORDER: [&str; 23] = [
    "name",
    "aliases",
    "basedOn",
    "next",
    "link",
    "autoRedefine",
    "hidden",
    "uiPriority",
    "semiHidden",
    "unhideWhenUsed",
    "qFormat",
    "locked",
    "personal",
    "personalCompose",
    "personalReply",
    "rsid",
    "pPr",
    "rPr",
    "tblPr",
    "trPr",
    "tcPr",
    "tblStylePr",
    "",
];

fn put(e: &mut El, part: Option<El>, name: &str) {
    e.kids.retain(|k| !matches!(k, Node::El(k) if k.name == name));
    let Some(part) = part else { return };
    let rank = |n: &str| ORDER.iter().position(|o| *o == key_of(n)).unwrap_or(ORDER.len());
    let mine = rank(name);
    let at = e.kids.iter().position(|k| matches!(k, Node::El(k) if rank(&k.name) > mine));
    e.kids.insert(at.unwrap_or(e.kids.len()), Node::El(part));
}

impl StyleDraft {
    fn read(e: El, own: bool) -> Option<StyleDraft> {
        let id = Arc::<str>::from(e.attr("w:styleId")?);
        let text = |n: &str| e.get(n).and_then(El::val).map(Arc::<str>::from);
        let props = |n: &str| e.get(n).map_or_else(Props::default, props_of);
        Some(StyleDraft {
            name: text("w:name").unwrap_or(id.clone()).to_string(),
            kind: match e.attr("w:type") {
                Some("character") => StyleKind::Character,
                Some("table") => StyleKind::Table,
                Some("numbering") => StyleKind::Numbering,
                _ => StyleKind::Paragraph,
            },
            based_on: text("w:basedOn"),
            next: text("w:next"),
            para: props("w:pPr"),
            run: props("w:rPr"),
            id: own.then_some(id),
            source: e,
        })
    }

    /// The style of the document with this id, to change it.
    pub fn of(snap: &Snapshot, id: &str) -> Option<StyleDraft> {
        Self::read(snap.styles.get(&format!("style:{id}"))?, true)
    }

    /// The styles that every document can use and this one does not have yet, with their place in the
    /// order of styles.
    pub fn missing(f: &Formats) -> Vec<(StyleDraft, u32)> {
        let all = template::styles();
        // The same style may go by another id here.
        let here = |id: &Option<Arc<str>>| {
            let id = id.as_ref()?;
            let e = all.iter().find(|e| e.attr("w:styleId") == Some(id))?;
            if e.attr("w:default").is_some() && e.attr("w:type") == Some("paragraph") {
                return Some(f.default_style().clone()).filter(|s| !s.is_empty());
            }
            f.named(e.get("w:name")?.val()?).map(|s| s.id.clone())
        };
        let new = all.iter().filter(|e| e.get("w:qFormat").is_some() && e.attr("w:default").is_none());
        new.filter_map(|e| {
            let order = e.get("w:uiPriority").and_then(|p| p.val()?.parse().ok()).unwrap_or(0);
            let mut d = Self::read(e.clone(), false).filter(|d| f.named(&d.name).is_none())?;
            (d.based_on, d.next) = (here(&d.based_on), here(&d.next));
            Some((d, order))
        })
        .collect()
    }

    /// A paragraph style made from a paragraph and its letters.
    pub fn new(name: &str, based_on: Option<Arc<str>>, para: &Props, run: &Props) -> StyleDraft {
        let not_looks = ["pStyle", "rPr", "sectPr", "pPrChange", "cnfStyle", "divId", "framePr"];
        let para = para.iter().filter(|(k, _)| !not_looks.contains(k));
        let run = run.iter().filter(|(k, _)| !["rStyle", "rPrChange", "ins", "del", "moveFrom", "moveTo"].contains(k));
        let all = |(k, v): (&str, &str)| (k.to_string(), v.to_string());
        let source =
            El::new("w:style").with("w:type", "paragraph").with("w:customStyle", "1").child(El::new("w:qFormat"));
        StyleDraft {
            name: name.into(),
            kind: StyleKind::Paragraph,
            based_on,
            next: None,
            para: para.map(all).collect(),
            run: run.map(all).collect(),
            id: None,
            source,
        }
    }

    /// The style whose look this one starts from.
    fn base<'a>(&'a self, f: &'a Formats) -> &'a str {
        match (&self.based_on, self.kind) {
            (Some(s), StyleKind::Paragraph) => s,
            (None, StyleKind::Paragraph) => "",
            // Letters with a character style are seen in the middle of ordinary text.
            _ => f.default_style(),
        }
    }

    /// What it looks like.
    pub fn look(&self, f: &Formats) -> (ParaFormat, CharFormat) {
        let base = self.base(f);
        (f.para_over(base, None, &self.para), f.run(base, None, &self.run))
    }

    pub fn change_run(&mut self, f: &Formats, change: &CharChange) {
        self.run = f.change_run(self.base(f), None, &self.run, change);
    }

    pub fn change_para(&mut self, f: &Formats, change: &ParaChange) {
        self.para = f.change_para(self.base(f), None, &self.para, change);
    }

    /// Takes over what a paragraph and its letters say on top of this style.
    pub fn absorb(&mut self, para: &Props, run: &Props) {
        let own = StyleDraft::new("", None, para, run);
        (self.para, self.run) = (over(&self.para, &own.para), over(&self.run, &own.run));
    }
}

/// An id that no style has yet. Ids are the name without spaces and signs.
fn free_id(snap: &Snapshot, name: &str) -> String {
    let base: String =
        name.split_whitespace().map(|w| w[..1.min(w.len())].to_uppercase() + w.get(1..).unwrap_or("")).collect();
    let base: String = base.chars().filter(|c| c.is_alphanumeric()).collect();
    let base = if base.is_empty() { "Style".to_string() } else { base };
    let taken =
        |id: &str| snap.styles.keys().filter_map(|k| k.strip_prefix("style:")).any(|k| k.eq_ignore_ascii_case(id));
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}{n}") })
        .find(|id| !taken(id))
        .expect("some are free")
}

impl Editor<'_> {
    /// Puts a style into the document, new or in place of what it was, and returns its id.
    pub fn keep_style(&mut self, d: &StyleDraft) -> Result<Arc<str>> {
        let snap = self.snapshot().clone();
        let known = |id: &Arc<str>| snap.styles.get(&format!("style:{id}")).is_some();
        let id = match &d.id {
            Some(id) => id.clone(),
            None => free_id(&snap, &d.name).into(),
        };
        let mut e = d.source.clone();
        e.set("w:styleId", &id);
        let val = |name: &str, v: &str| El::new(name).with("w:val", v);
        put(&mut e, Some(val("w:name", &d.name)), "w:name");
        // Two styles must not be based on each other. The document keeps what it had then.
        let based = d.based_on.as_ref().filter(|b| **b != id && known(b) && !leads_to(&snap, b, &id));
        put(&mut e, based.map(|b| val("w:basedOn", b)), "w:basedOn");
        let next = d.next.as_ref().filter(|n| **n != id && known(n));
        put(&mut e, next.map(|n| val("w:next", n)), "w:next");
        let props = |name: &str, p: &Props, order: &[&str]| {
            (!p.is_empty()).then(|| parse_fragment(&format!("<{name}>{}</{name}>", order::join(p, order)))).transpose()
        };
        put(&mut e, props("w:pPr", &d.para, order::PPR)?, "w:pPr");
        put(&mut e, props("w:rPr", &d.run, order::RPR)?, "w:rPr");
        self.define("styles", &format!("style:{id}"), Some(&e.to_string()))?;
        Ok(id)
    }
}

/// Whether going from a style to the one it is based on, and so on, comes by `to`.
pub fn leads_to(snap: &Snapshot, from: &str, to: &str) -> bool {
    let mut at = Some(from.to_string());
    for _ in 0..64 {
        let Some(id) = at else { return false };
        if id == to {
            return true;
        }
        at = snap.styles.get(&format!("style:{id}")).and_then(|e| Some(e.get("w:basedOn")?.val()?.to_string()));
    }
    true
}
