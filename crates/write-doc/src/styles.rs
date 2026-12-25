//! Making and changing styles.
use crate::{
    CharChange, Editor, ParaChange, Result,
    document::Snapshot,
    edit::props_of,
    format::*,
    levels::style_list,
    model::Props,
    order, template,
    xml::{El, parse_fragment},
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

fn put(e: &mut El, part: Option<El>, name: &str) {
    order::replace(e, name, part, order::STYLE);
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
    /// order of styles. Some are only offered once something in the document uses them.
    pub fn missing(f: &Formats) -> Vec<(StyleDraft, u32)> {
        let has = |e: &El, what: &str| e.get(what).is_some();
        let offered = |e: &El| has(e, "w:qFormat") && !has(e, "w:unhideWhenUsed") && e.attr("w:default").is_none();
        Self::usual_ones(f, offered)
    }

    /// A style by name that every document can use, when this one does not have it yet.
    pub fn usual(f: &Formats, name: &str) -> Option<StyleDraft> {
        let named = |e: &El| e.get("w:name").and_then(El::val) == Some(name);
        Self::usual_ones(f, named).pop().map(|s| s.0).or_else(|| Self::for_table(f, name))
    }

    fn for_table(f: &Formats, name: &str) -> Option<StyleDraft> {
        let all = crate::table::styles::usual(f.theme());
        let e = all.into_iter().map(|(_, e)| e).find(|e| e.get("w:name").and_then(El::val) == Some(name))?;
        let base = f.named("Normal Table").map(|s| s.id.clone());
        Some(StyleDraft { based_on: base, ..Self::read(e, false)? })
    }

    fn usual_ones(f: &Formats, wanted: impl Fn(&El) -> bool) -> Vec<(StyleDraft, u32)> {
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
        let new = all.iter().filter(|e| wanted(e));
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

    /// The id it has in the document, or gets there, and its definition.
    pub(crate) fn define(&self, snap: &Snapshot) -> Result<(Arc<str>, String)> {
        let known = |id: &Arc<str>| snap.styles.get(&format!("style:{id}")).is_some();
        let id = match &self.id {
            Some(id) => id.clone(),
            None => free_id(snap, self).into(),
        };
        let mut e = self.source.clone();
        e.set("w:styleId", &id);
        let val = |name: &str, v: &str| El::new(name).with("w:val", v);
        put(&mut e, Some(val("w:name", &self.name)), "w:name");
        // Two styles must not be based on each other. The document keeps what it had then.
        let based = self.based_on.as_ref().filter(|b| **b != id && known(b) && !leads_to(snap, b, &id));
        put(&mut e, based.map(|b| val("w:basedOn", b)), "w:basedOn");
        let next = self.next.as_ref().filter(|n| **n != id && known(n));
        put(&mut e, next.map(|n| val("w:next", n)), "w:next");
        let props = |name: &str, p: &Props, order: &[&str]| {
            (!p.is_empty()).then(|| parse_fragment(&format!("<{name}>{}</{name}>", order::join(p, order)))).transpose()
        };
        put(&mut e, props("w:pPr", &self.para, order::PPR)?, "w:pPr");
        put(&mut e, props("w:rPr", &self.run, order::RPR)?, "w:rPr");
        Ok((id, e.to_string()))
    }

    /// Takes over what a paragraph and its letters say on top of this style.
    pub fn absorb(&mut self, para: &Props, run: &Props) {
        let own = StyleDraft::new("", None, para, run);
        (self.para, self.run) = (over(&self.para, &own.para), over(&self.run, &own.run));
    }

    /// Whether it gets a number from one that it is based on.
    pub(crate) fn numbered_above(&self, snap: &Snapshot) -> bool {
        let mut at = self.based_on.clone();
        for _ in 0..64 {
            let Some(e) = at.and_then(|id| snap.styles.get(&format!("style:{id}"))) else { return false };
            let num = e.get("w:pPr").and_then(|p| p.get("w:numPr")?.get("w:numId")?.val()?.parse::<i32>().ok());
            if let Some(num) = num {
                return num != 0;
            }
            at = e.get("w:basedOn").and_then(El::val).map(Arc::from);
        }
        false
    }
}

/// An id that no style has yet. Like those of Word, ids are the plain letters and digits of the name.
fn free_id(snap: &Snapshot, d: &StyleDraft) -> String {
    let word = |w: &str| {
        let mut letters = w.chars().filter(char::is_ascii_alphanumeric);
        letters.next().into_iter().map(|c| c.to_ascii_uppercase()).chain(letters).collect::<String>()
    };
    let base: String = d.name.split_whitespace().map(word).collect();
    let base = if base.is_empty() { "Style".to_string() } else { base };
    let taken =
        |id: &str| snap.styles.keys().filter_map(|k| k.strip_prefix("style:")).any(|k| k.eq_ignore_ascii_case(id));
    // One that every document can use has an id already.
    if let Some(id) = d.source.attr("w:styleId").filter(|id| !taken(id)) {
        return id.to_string();
    }
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}{n}") })
        .find(|id| !taken(id))
        .expect("some are free")
}

impl Editor<'_> {
    /// The id of a style by name that every document can use, which this one gets when it is new.
    pub(crate) fn usual_style(&mut self, name: &str) -> Result<Option<Arc<str>>> {
        let f = Formats::new(self.snapshot());
        if let Some(s) = f.named(name) {
            return Ok(Some(s.id.clone()));
        }
        let Some(mut d) = StyleDraft::usual(&f, name) else { return Ok(None) };
        // The title of a table of contents looks like a chapter and is none.
        if !d.para.has("numPr") && d.numbered_above(self.snapshot()) {
            d.para = d.para.with("numPr", Some(&style_list(0, 0)));
        }
        self.keep_style(&d).map(Some)
    }

    /// Puts a style into the document, new or in place of what it was, and returns its id.
    pub fn keep_style(&mut self, d: &StyleDraft) -> Result<Arc<str>> {
        let (id, xml) = d.define(self.snapshot())?;
        self.define("styles", &format!("style:{id}"), Some(&xml))?;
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
