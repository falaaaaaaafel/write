//! The citations of a document, in the form that Zotero gives them. That way they can be worked on with both.
use crate::{
    Editor, NoteKind, NoteRef, Pos, Result, Snapshot,
    citing::LIST,
    field::Field,
    home::PROPERTIES,
    model::{Obj, Para},
    placing::token,
    refs::Host,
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
#[derive(Clone, Debug)]
pub(crate) enum Prefs {
    /// As Zotero has written it since long.
    Xml(El),
    Json(Value),
}

/// The names of the properties, which take no more than so many letters each.
const PIECE: &str = "ZOTERO_PREF_";
const LONGEST: usize = 255;

/// The numbers that Zotero has for notes.
const NOTES: [(i64, NoteKind); 2] = [(1, NoteKind::Foot), (2, NoteKind::End)];

impl NoteKind {
    /// The kind of notes with a number of Zotero. `None` is the text itself.
    pub(crate) fn of_zotero(number: i64) -> Option<NoteKind> {
        NOTES.iter().find(|n| n.0 == number).map(|n| n.1)
    }
}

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

    pub(crate) fn read(text: &str) -> Option<Prefs> {
        match text.trim_start().starts_with('{') {
            true => serde_json::from_str(text).ok().filter(Value::is_object).map(Prefs::Json),
            false => parse_fragment(text).ok().filter(|e| e.name == "data").map(Prefs::Xml),
        }
    }

    /// What citations are in a document, by the name that Zotero has for it.
    pub(crate) fn field_type(&self) -> Option<String> {
        match self {
            Prefs::Xml(data) => {
                let pref = data.get("prefs")?.els().find(|e| e.attr("name") == Some("fieldType"))?;
                pref.attr("value").map(str::to_string)
            }
            Prefs::Json(data) => data["prefs"]["fieldType"].as_str().map(str::to_string),
        }
    }

    pub(crate) fn set_field_type(&mut self, name: &str) {
        self.set_pref("fieldType", json!(name));
    }

    fn set_pref(&mut self, name: &str, value: Value) {
        match self {
            Prefs::Xml(data) => {
                if data.get("prefs").is_none() {
                    *data = std::mem::take(data).child(El::new("prefs"));
                }
                let Some(prefs) = data.get_mut("prefs") else { return };
                let is_it = |e: &El| e.attr("name") == Some(name);
                if !prefs.els().any(is_it) {
                    *prefs = std::mem::take(prefs).child(El::new("pref").with("name", name));
                }
                let value = value.as_str().map_or_else(|| value.to_string(), str::to_string);
                prefs.els_mut().filter(|e| is_it(e)).for_each(|e| e.set("value", &value));
            }
            Prefs::Json(data) => {
                if !data["prefs"].is_object() {
                    data["prefs"] = json!({});
                }
                data["prefs"][name] = value;
            }
        }
    }

    /// Whether both say the same about the document. Zotero also keeps there who worked on it last.
    pub(crate) fn is_like(&self, other: &Prefs) -> bool {
        let bare = |p: &Prefs| match p.clone() {
            Prefs::Xml(mut data) => {
                data.unset("zotero-version");
                if let Some(e) = data.get_mut("session") {
                    e.unset("id");
                }
                data.to_string()
            }
            Prefs::Json(mut data) => {
                if let Some(data) = data.as_object_mut() {
                    ["sessionID", "zoteroVersion"].iter().for_each(|n| drop(data.shift_remove(*n)));
                }
                data.to_string()
            }
        };
        bare(self) == bare(other)
    }

    pub(crate) fn style(&self) -> Option<CiteStyle> {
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
        let notes = notes.and_then(NoteKind::of_zotero);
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
            }
            Prefs::Json(data) => {
                if !data["style"].is_object() {
                    data["style"] = json!({});
                }
                data["style"]["styleID"] = json!(s.id);
                data["style"]["locale"] = json!(s.language);
            }
        }
        self.set_pref("noteType", json!(notes));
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
    pub(crate) fn cite_prefs(&self) -> Option<Prefs> {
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

    pub(crate) fn keep_prefs(&mut self, prefs: &Prefs) -> Result<()> {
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
    /// The box that it is in. The places of its field are those in a paragraph of that.
    pub(crate) host: Option<Host>,
}

impl InText {
    /// Where the text has it. One in a box is where the box belongs.
    pub(crate) fn start(&self) -> Pos {
        self.host.map_or(self.field.range.start, |h| h.at)
    }
}

/// What the codes of all fields of Zotero begin with.
pub(crate) const BEGIN: &str = "ADDIN ZOTERO_";

/// What comes after that for a citation. It once had another name.
const ITEMS: [&str; 2] = ["ITEM", "CITATION"];

/// What the code of a field of Zotero says after the beginning that all of them have. `None` for any other field.
pub(crate) fn of_zotero(code: &str) -> Option<&str> {
    let code = code.trim();
    code.get(..BEGIN.len()).filter(|b| b.eq_ignore_ascii_case(BEGIN)).map(|b| &code[b.len()..])
}

/// What the code of a field of Zotero says after its name, if it has one of these.
pub(crate) fn json_in(code: &str, names: &[&str]) -> Option<Value> {
    let name = of_zotero(code)?.split_whitespace().next()?;
    names.iter().find(|n| n.eq_ignore_ascii_case(name))?;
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
            // One without any is known by all that is said about it.
            addresses.push(format!("id:{}", text("id").unwrap_or_else(|| item["itemData"].to_string())));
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

    fn read(&mut self, named: &mut Named, p: &Para, f: Field, note: u32, host: Option<Host>) {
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
            host,
        });
    }
}

/// What one comes upon in a paragraph where citations can be.
pub(crate) enum Met {
    Field(Field),
    /// The paragraphs in a box.
    Box(Vec<Para>),
    Note(NoteRef),
}

/// The fields in a paragraph in the order in which they begin. What stands in the text of a citation goes with that.
fn fields_of(p: &Para) -> Vec<Field> {
    let mut out = if p.has_fields() { p.fields() } else { Vec::new() };
    out.sort_by_key(|f| f.range.start);
    let mut end = 0;
    out.retain(|f| {
        let inside = f.range.end <= end;
        let said = of_zotero(&f.code).filter(|_| !inside);
        if said.is_some_and(|said| ITEMS.iter().any(|name| said.starts_with(name))) {
            end = f.range.end;
        }
        !inside
    });
    out
}

/// The boxes in a paragraph that have something of Zotero.
pub(crate) fn cite_boxes(p: &Para) -> impl Iterator<Item = (usize, &Obj)> {
    p.spans().filter_map(|(at, r)| Some((at, r.obj.as_ref().filter(|o| o.has_boxes_with(BEGIN))?)))
}

/// What there is in a paragraph, in that order.
pub(crate) fn met_in(p: &Para) -> Vec<(usize, Met)> {
    let mut out: Vec<_> = NoteRef::all_in(p).map(|(at, note, _)| (at, Met::Note(note))).collect();
    if p.has_fields() {
        out.extend(fields_of(p).into_iter().map(|f| (f.range.start, Met::Field(f))));
        out.extend(cite_boxes(p).map(|(at, o)| (at, Met::Box(o.boxed(0)))));
        out.sort_by_key(|m| m.0);
    }
    out
}

impl Snapshot {
    /// The citations in a paragraph, as fields.
    pub fn citations_in(&self, p: &Para) -> Vec<Field<Pos>> {
        let is_ours = |f: &Field| json_in(&f.code, &ITEMS).is_some();
        fields_of(p).into_iter().filter(is_ours).map(|f| f.of_para(p.id)).collect()
    }

    /// The citation around a place or beside it.
    pub fn citation_at(&self, pos: Pos) -> Option<Field<Pos>> {
        let p = self.para(pos.para).filter(|_| self.can_have_citations(pos.para))?;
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
            for (at, met) in met_in(p) {
                match met {
                    Met::Field(f) => out.read(&mut named, p, f, 0, None),
                    Met::Box(all) => {
                        for (nth, q) in all.iter().enumerate() {
                            let host = Some(Host { at: Pos { para: p.id, at }, nth });
                            fields_of(q).into_iter().for_each(|f| out.read(&mut named, q, f, 0, host));
                        }
                    }
                    Met::Note(note) => {
                        let count = counts.entry(note.kind).or_default();
                        *count += 1;
                        if !seen.insert(note.clone()) {
                            continue;
                        }
                        for q in notes.get(&note).into_iter().flat_map(|g| g.paras()) {
                            fields_of(q).into_iter().for_each(|f| out.read(&mut named, q, f, *count, None));
                        }
                    }
                }
            }
        }
        (out.sources, out.places) = (named.sources, named.places);
        out
    }
}
