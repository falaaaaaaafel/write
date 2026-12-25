//! The citations of a document, in the form that Zotero gives them. That way they can be worked on with both.
use crate::{
    Editor, NoteKind, NoteRef, Pos, Result, Snapshot,
    citing::LIST,
    field::Field,
    home::PROPERTIES,
    model::Para,
    placing::token,
    sources::Source,
    xml::{El, parse_fragment},
};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use write_cite::{Citation, Cite};

/// How the citations of a document are written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CiteStyle {
    /// The address of the style, such as `http://www.zotero.org/styles/apa`.
    pub id: String,
    /// The language of its words, such as `en-US`. Empty for that of the style.
    pub language: String,
    /// The kind of notes that they are in, if they are not in the text.
    pub notes: Option<NoteKind>,
}

/// What Zotero keeps in the properties of a document. All that is not about the style stays as it is.
enum Prefs {
    /// As Zotero has written it since long.
    Xml(El),
    Json(Value),
}

/// The names of the properties, which take no more than so many letters each.
const PIECE: &str = "ZOTERO_PREF_";
const LONGEST: usize = 255;

/// The numbers that Zotero has for notes.
const NOTES: [(i64, NoteKind); 2] = [(1, NoteKind::Foot), (2, NoteKind::End)];

fn piece(n: usize) -> String {
    format!("property:{PIECE}{n}")
}

impl Prefs {
    fn new() -> Prefs {
        let field = El::new("pref").with("name", "fieldType").with("value", "Field");
        let data = El::new("data").with("data-version", 3).with("zotero-version", "Write");
        let style = El::new("style").with("hasBibliography", 1).with("bibliographyStyleHasBeenSet", 0);
        let data = data.child(El::new("session").with("id", token())).child(style);
        Prefs::Xml(data.child(El::new("prefs").child(field)))
    }

    fn read(text: &str) -> Option<Prefs> {
        match text.trim_start().starts_with('{') {
            true => serde_json::from_str(text).ok().filter(Value::is_object).map(Prefs::Json),
            false => parse_fragment(text).ok().filter(|e| e.name == "data").map(Prefs::Xml),
        }
    }

    fn style(&self) -> Option<CiteStyle> {
        let (id, language, notes) = match self {
            Prefs::Xml(data) => {
                let style = data.get("style")?;
                let named = |e: &&El| e.attr("name") == Some("noteType");
                let notes = data.get("prefs").and_then(|p| p.els().find(named)?.attr("value")?.parse().ok());
                (style.attr("id")?, style.attr("locale"), notes)
            }
            Prefs::Json(data) => {
                let (style, notes) = (&data["style"], &data["prefs"]["noteType"]);
                let notes = notes.as_i64().or_else(|| notes.as_str()?.parse().ok());
                (style["styleID"].as_str()?, style["locale"].as_str(), notes)
            }
        };
        let notes = NOTES.iter().find(|n| Some(n.0) == notes).map(|n| n.1);
        Some(CiteStyle { id: id.to_string(), language: language.unwrap_or_default().to_string(), notes })
    }

    fn set_style(&mut self, s: &CiteStyle) {
        let notes = NOTES.iter().find(|n| Some(n.1) == s.notes).map_or(0, |n| n.0);
        match self {
            Prefs::Xml(data) => {
                if data.get("style").is_none() {
                    *data = std::mem::take(data).child(El::new("style"));
                }
                if let Some(style) = data.get_mut("style") {
                    style.set("id", &s.id);
                    style.set("locale", &s.language);
                }
                if data.get("prefs").is_none() {
                    *data = std::mem::take(data).child(El::new("prefs"));
                }
                if let Some(prefs) = data.get_mut("prefs") {
                    let about_notes = |e: &El| e.attr("name") == Some("noteType");
                    if !prefs.els().any(about_notes) {
                        *prefs = std::mem::take(prefs).child(El::new("pref").with("name", "noteType"));
                    }
                    prefs.els_mut().filter(|e| about_notes(e)).for_each(|e| e.set("value", notes));
                }
            }
            Prefs::Json(data) => {
                for part in ["style", "prefs"] {
                    if !data[part].is_object() {
                        data[part] = json!({});
                    }
                }
                data["style"]["styleID"] = json!(s.id);
                data["style"]["locale"] = json!(s.language);
                data["prefs"]["noteType"] = json!(notes);
            }
        }
    }
}

impl std::fmt::Display for Prefs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Prefs::Xml(e) => write!(f, "{e}"),
            Prefs::Json(v) => write!(f, "{v}"),
        }
    }
}

impl Snapshot {
    fn cite_prefs(&self) -> Option<Prefs> {
        let text = |n| self.properties.get(&piece(n)).map(|e| e.text());
        Prefs::read(&(1..).map_while(text).collect::<String>())
    }

    /// How the citations of the document are written. `None` if that was never chosen.
    pub fn cite_style(&self) -> Option<CiteStyle> {
        self.cite_prefs()?.style().filter(|s| !s.id.is_empty())
    }
}

impl Editor<'_> {
    /// Chooses how citations are written. Those that there are stay as they are until they are written anew.
    pub fn set_cite_style(&mut self, style: &CiteStyle) -> Result<()> {
        let mut prefs = self.snapshot().cite_prefs().unwrap_or_else(Prefs::new);
        prefs.set_style(style);
        self.keep_prefs(&prefs)
    }

    fn keep_prefs(&mut self, prefs: &Prefs) -> Result<()> {
        let letters: Vec<char> = prefs.to_string().chars().collect();
        let pieces: Vec<String> = letters.chunks(LONGEST).map(|c| c.iter().collect()).collect();
        for (n, text) in pieces.iter().enumerate() {
            self.set_property(&format!("{PIECE}{}", n + 1), text)?;
        }
        // Those of a longer text that was there before.
        let mut n = pieces.len() + 1;
        while self.entry(PROPERTIES, &piece(n)).is_some() {
            self.define(PROPERTIES, &piece(n), None)?;
            n += 1;
        }
        Ok(())
    }
}

/// A citation in the text or in a note.
#[derive(Clone, Debug)]
pub struct InText {
    pub field: Field<Pos>,
    /// What it cites. Sources go by their keys.
    pub citation: Citation,
    /// Its text is the writer's own, and stays as it is.
    pub own: bool,
    /// All that the field says.
    pub(crate) code: Value,
    /// What it says about each of the sources.
    pub(crate) items: Vec<Value>,
}

/// What the codes of citations begin with, and after it their name for what follows.
const ITEMS: [&str; 2] = ["ADDIN ZOTERO_ITEM", "ADDIN ZOTERO_CITATION"];

/// What the code of a field says after its name, if it begins like one of these.
pub(crate) fn json_in(code: &str, begins: &[&str]) -> Option<Value> {
    let mut words = code.split_whitespace();
    let name = [words.next()?, words.next()?].join(" ");
    begins.iter().find(|b| b.eq_ignore_ascii_case(&name))?;
    serde_json::from_str(code.get(code.find('{')?..=code.rfind('}')?)?).ok().filter(Value::is_object)
}

/// Whether the text of a citation is the writer's own.
fn is_own(code: &Value, p: &Para, f: &Field) -> bool {
    let props = &code["properties"];
    let changed = |plain: &str| plain != p.plain_in(f.result.clone());
    let told = props["dontUpdate"] == true || props["custom"].is_string();
    f.locked || told || props["plainCitation"].as_str().is_some_and(changed)
}

/// The sources that citations name. One can have several addresses, of which each citation tells some.
#[derive(Default)]
struct Named {
    sources: Vec<Source>,
    places: HashMap<String, usize>,
}

impl Named {
    fn add(&mut self, addresses: Vec<String>, data: Option<&Map<String, Value>>) -> Option<usize> {
        let known = addresses.iter().find_map(|a| self.places.get(a)).copied();
        let at = known.unwrap_or(self.sources.len());
        if known.is_none() {
            self.sources.push(Source { key: addresses.first()?.clone(), data: Map::new(), cited: 0 });
        }
        for a in addresses {
            self.places.entry(a).or_insert(at);
        }
        let source = &mut self.sources[at];
        if let Some(data) = data.filter(|_| source.data.is_empty()) {
            source.data = data.clone();
        }
        Some(at)
    }

    /// What one source of a citation is, and what is said about it.
    fn read(&mut self, item: &Value) -> Option<Cite> {
        let text = |name: &str| match &item[name] {
            Value::String(s) => Some(s.clone()).filter(|s| !s.is_empty()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        };
        let is_on = |name: &str| item[name].as_bool().unwrap_or_else(|| item[name].as_i64() == Some(1));
        let mut addresses: Vec<String> = Vec::new();
        for v in [&item["uris"], &item["uri"]] {
            match v {
                Value::Array(all) => addresses.extend(all.iter().filter_map(|u| u.as_str().map(str::to_string))),
                Value::String(one) => addresses.push(one.clone()),
                _ => {}
            }
        }
        if addresses.is_empty() {
            addresses.push(format!("id:{}", text("id")?));
        }
        let at = self.add(addresses, item["itemData"].as_object())?;
        self.sources[at].cited += 1;
        Some(Cite {
            id: self.sources[at].key.clone(),
            locator: text("locator"),
            label: text("label"),
            prefix: text("prefix").unwrap_or_default(),
            suffix: text("suffix").unwrap_or_default(),
            suppress_author: is_on("suppress-author"),
            author_only: is_on("author-only"),
            place: None,
            near: false,
        })
    }
}

/// The citations of a document, in the order in which one reads them, and what they cite.
pub(crate) struct Cited {
    pub all: Vec<InText>,
    pub sources: Vec<Source>,
    /// Where the source with an address is among these.
    places: HashMap<String, usize>,
}

impl Cited {
    /// The key of the source with one of these addresses, if anything cites it.
    pub fn key_of(&self, addresses: &[String]) -> Option<String> {
        addresses.iter().find_map(|a| self.places.get(a)).map(|at| self.sources[*at].key.clone())
    }

    /// All addresses that the citations have for the source with one of them.
    pub fn addresses_of(&self, address: &str) -> Vec<String> {
        let Some(at) = self.places.get(address) else { return Vec::new() };
        self.places.iter().filter(|p| p.1 == at).map(|p| p.0.clone()).collect()
    }

    /// Whether more than the address of a source is known.
    pub fn has_data(&self, key: &str) -> bool {
        self.places.get(key).is_some_and(|at| !self.sources[*at].data.is_empty())
    }

    fn read(&mut self, named: &mut Named, p: &Para, f: Field, note: u32) {
        let Some(code) = json_in(&f.code, &ITEMS) else { return };
        let all = code["citationItems"].as_array().into_iter().flatten();
        let (cites, items) = all.filter_map(|i| Some((named.read(i)?, i.clone()))).unzip();
        let own = is_own(&code, p, &f);
        let props = &code["properties"];
        self.all.push(InText {
            field: f.of_para(p.id),
            citation: Citation { cites, note, unsorted: props["unsorted"] == true },
            own,
            code,
            items,
        });
    }
}

impl Snapshot {
    /// The citations in a paragraph, as fields.
    pub fn citations_in(&self, p: &Para) -> Vec<Field<Pos>> {
        let is_ours = |f: &Field| json_in(&f.code, &ITEMS).is_some();
        let fields = if p.has_fields() { p.fields() } else { Vec::new() };
        fields.into_iter().filter(is_ours).map(|f| f.of_para(p.id)).collect()
    }

    /// The citation around a place or beside it.
    pub fn citation_at(&self, pos: Pos) -> Option<Field<Pos>> {
        let p = self.para(pos.para).filter(|_| self.takes_citations(pos))?;
        self.citations_in(p).into_iter().find(|f| (f.range.start.at..=f.range.end.at).contains(&pos.at))
    }

    /// Whether a field is a citation or a list of sources whose text Write works out.
    pub(crate) fn writes_cites(&self, f: &Field<Pos>) -> bool {
        let is_list = json_in(&f.code, &[LIST]).is_some();
        let is_citation = || {
            let code = json_in(&f.code, &ITEMS)?;
            let p = self.para(f.range.start.para).filter(|p| p.id == f.range.end.para)?;
            Some(!is_own(&code, p, &f.within()))
        };
        (is_list || is_citation() == Some(true)) && self.knows_cite_style()
    }

    /// The citations in the order in which one reads them: those of a note come where the text refers to it.
    pub fn citations(&self) -> Vec<InText> {
        self.cited().all
    }

    pub(crate) fn cited(&self) -> Cited {
        let (mut out, mut named) =
            (Cited { all: Vec::new(), sources: Vec::new(), places: HashMap::new() }, Named::default());
        let notes = self.all_notes();
        let mut seen = HashSet::new();
        // Notes of each kind are counted on their own.
        let mut counts: HashMap<NoteKind, u32> = HashMap::new();
        for p in self.body().paras() {
            let mut fields = p.fields();
            fields.sort_by_key(|f| f.range.start);
            let mut fields = fields.into_iter().peekable();
            for (at, note, _) in NoteRef::all_in(p) {
                while let Some(f) = fields.next_if(|f| f.range.start < at) {
                    out.read(&mut named, p, f, 0);
                }
                let count = counts.entry(note.kind).or_default();
                *count += 1;
                if !seen.insert(note.clone()) {
                    continue;
                }
                for q in notes.get(&note).into_iter().flat_map(|g| g.paras()) {
                    q.fields().into_iter().for_each(|f| out.read(&mut named, q, f, *count));
                }
            }
            fields.for_each(|f| out.read(&mut named, p, f, 0));
        }
        (out.sources, out.places) = (named.sources, named.places);
        out
    }
}
