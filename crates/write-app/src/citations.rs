//! Citations in the window: their buttons, their lists, and how sources are called there.
use crate::{
    act::{Act, Drop},
    kit::{big, group, low, stack},
    popup::{Item, Pick},
    runs::{entries, sheet},
    size::px,
    theme::{Theme, theme},
    window::Shell,
};
use gpui::{Context, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*};
use serde_json::{Map, Value};
use std::rc::Rc;
use write_doc::{CiteStyle, Errand, Source};
use write_session::Session;

/// What a list of sources can be called.
const TITLES: [&str; 4] = ["References", "Bibliography", "Works Cited", "Daftar Pustaka"];
/// The size of the letters on the little pictures.
const SMALL: f32 = 7.5;

impl Shell {
    pub(crate) fn citations(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let here = self.session(cx, |s| (s.can_cite(), s.is_at_citation(), s.takes_contents(), s.has_source_list()));
        let (can, at, takes, listed) = here.unwrap_or_default();
        let name = if at { "Edit Citation…" } else { "Insert Citation…" };
        let more = stack()
            .child(low("book", t.green, "Sources…", Act::Sources(None, None), true))
            .child(low("sliders-horizontal", t.blue, "Citation Style…", Act::CiteStyle, true))
            .child(self.low_opener("plugs-connected", t.rose, Drop::Zotero, true));
        let row = div()
            .flex()
            .gap(px(2.0))
            .child(big("quotes", t.green, name, Act::Cite(None), can || at))
            .child(self.opener_if(takes || listed, "books", t.green, Drop::Bibliography))
            .child(more);
        group("Citations", row)
    }
}

/// The lists of sources that can be put in, as they would look with the sources that there are.
pub fn bibliography_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let style = s.cite_style_or_usual();
    let sample: Rc<[_]> = s.try_cite_style(&style, None).map(|s| s.entries).unwrap_or_default().into();
    let pick = |name: &'static str, title: Option<&'static str>| {
        let sample = sample.clone();
        let face = move || {
            let title = title.map(|name| {
                div().pb(px(SMALL * 0.6)).text_size(px(SMALL * 1.5)).font_weight(FontWeight::BOLD).child(name)
            });
            let list = sheet(SMALL).size_full().p(px(9.0)).overflow_hidden().children(title);
            div().size_full().p(px(7.0)).child(list.child(entries(&sample, SMALL))).into_any_element()
        };
        Pick { name: name.into(), face: Rc::new(face), act: Act::SourceList(title), more: None, on: false }
    };
    let mut titles = TITLES.to_vec();
    if style.language.starts_with("id") {
        titles.rotate_right(1);
    }
    let mut picks: Vec<Pick> = titles.into_iter().map(|name| pick(name, Some(name))).collect();
    picks.push(pick("Without a Title", None));
    let mut items = Vec::new();
    if s.takes_contents() {
        items.extend([
            Item::Head("A List of All That Is Cited"),
            Item::Grid(3, (150.0, 112.0), 8.0, picks),
            Item::Line,
        ]);
    }
    items.push(Item::act("arrows-clockwise", t.blue, "Update Citations and Lists", Act::UpdateCitations, true));
    items
}

/// What a running Zotero can do, as its own buttons for word processors are called.
pub fn zotero_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let (cite, list) = (s.can_cite() || s.is_at_citation(), s.takes_contents() || s.has_source_list());
    let all = |image, tone, name, errand, on| Item::act(image, tone, name, Act::Zotero(errand), on);
    vec![
        Item::Head("With the Library in Zotero"),
        all("quotes", t.green, "Add or Edit Citation…", Errand::Cite, cite),
        all("books", t.green, "Add or Edit Bibliography…", Errand::Sources, list),
        Item::Line,
        all("arrows-clockwise", t.blue, "Refresh", Errand::Refresh, true),
        all("sliders-horizontal", t.blue, "Document Preferences…", Errand::Style, true),
    ]
}

/// What can be done with the citation at the caret.
pub fn citation_menu(s: &Session) -> Vec<Item> {
    if !s.is_at_citation() {
        return vec![];
    }
    let t = theme();
    vec![
        Item::act("quotes", t.green, "Edit Citation…", Act::Cite(None), true),
        Item::act("trash", t.rose, "Delete Citation", Act::DeleteCitation, true),
        Item::Line,
    ]
}

// --- How sources are called ---------------------------------------------------------------------

/// The names of those who made a source, as short as people say them, and the year.
pub fn short_name(data: &Map<String, Value>) -> String {
    let item = write_cite::Item::read(&Value::Object(data.clone()));
    let Some(item) = item else { return String::new() };
    let names = ["author", "editor", "director", "translator"].iter().map(|n| item.names(n));
    let names = names.into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    let called = |n: &write_cite::Name| match (n.whole.is_empty(), n.particle.is_empty()) {
        (false, _) => n.whole.clone(),
        (_, false) => format!("{} {}", n.particle, n.family),
        _ => n.family.clone(),
    };
    let names = match &names[..] {
        [] => ["publisher", "container-title"].iter().find_map(|n| item.text(n)).unwrap_or_default(),
        [one] => called(one),
        [one, two] => format!("{} & {}", called(one), called(two)),
        [one, ..] => format!("{} et al.", called(one)),
    };
    let year = item.date("issued").map(|d| match (d.from.year, d.said) {
        (0, said) => said.unwrap_or_default(),
        (year, _) => year.to_string(),
    });
    [names, year.unwrap_or_default()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What a source is called in a list: who made it, when, and its title.
pub fn long_name(data: &Map<String, Value>) -> String {
    let title = data.get("title").and_then(Value::as_str).unwrap_or_default();
    let title = if title.trim().is_empty() { "Without a title" } else { title };
    match short_name(data) {
        short if short.is_empty() => title.into(),
        short => format!("{short}, {title}"),
    }
}

/// A sign for the kind of a source.
pub fn sign(t: &Theme, data: &Map<String, Value>) -> (&'static str, Hsla) {
    match data.get("type").and_then(Value::as_str).unwrap_or_default() {
        "book" | "classic" | "collection" => ("book", t.green),
        "chapter" | "entry" | "entry-dictionary" | "entry-encyclopedia" => ("book-open", t.green),
        "article-newspaper" | "article-magazine" => ("newspaper", t.amber),
        "webpage" | "post" | "post-weblog" | "software" | "dataset" => ("globe-simple", t.violet),
        "thesis" => ("graduation-cap", t.rose),
        "bill" | "legal_case" | "legislation" | "regulation" | "treaty" | "hearing" | "patent" => ("scales", t.rose),
        "speech" | "interview" | "personal_communication" | "paper-conference" => ("chats-circle", t.amber),
        k if k.starts_with("article") => ("article", t.blue),
        _ => ("file-text", t.blue),
    }
}

/// The sources that a list in a dialog shows, and what they are found by.
pub struct Shown {
    pub all: Vec<Source>,
    /// All that is said about each of them, in small letters.
    says: Vec<String>,
    /// Which of them the list shows.
    pub seen: Vec<usize>,
}

/// All text in a value.
fn say(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => {
            out.push_str(&s.to_lowercase());
            out.push(' ');
        }
        Value::Number(n) => out.push_str(&format!("{n} ")),
        Value::Array(all) => all.iter().for_each(|v| say(v, out)),
        Value::Object(all) => all.values().for_each(|v| say(v, out)),
        _ => {}
    }
}

impl Shown {
    pub fn new(all: Vec<Source>) -> Shown {
        let says = |s: &Source| {
            let mut out = String::new();
            for name in ["author", "editor", "issued", "title", "container-title", "publisher", "DOI"] {
                s.data.get(name).iter().for_each(|v| say(v, &mut out));
            }
            out
        };
        let (says, seen) = (all.iter().map(says).collect(), (0..all.len()).collect());
        Shown { all, says, seen }
    }

    /// Shows only those in which all of these words are.
    pub fn sift(&mut self, words: &str) {
        let words = words.to_lowercase();
        let fits = |i: &usize| words.split_whitespace().all(|w| self.says[*i].contains(w));
        self.seen = (0..self.all.len()).filter(fits).collect();
    }

    pub fn find(&self, key: &str) -> Option<&Source> {
        self.all.iter().find(|s| s.key == key)
    }

    /// Where the list shows a source.
    pub fn place(&self, key: &str) -> Option<usize> {
        self.seen.iter().position(|i| self.all[*i].key == key)
    }

    /// The key of the source in a line of the list.
    pub fn key(&self, line: usize) -> Option<&str> {
        self.seen.get(line).map(|i| self.all[*i].key.as_str())
    }
}

/// What the note is called that a citation in a style goes to.
pub fn note_name(style: &CiteStyle) -> Option<SharedString> {
    style.notes.map(|k| format!("In a new {}", k.name()).into())
}
