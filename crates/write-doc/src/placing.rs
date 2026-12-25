//! Puts citations and lists of sources into the text, changes them, and moves them between the text and notes.
use crate::{
    Editor, Error, InText, NoteKind, NoteRef, Pos, Result, Snapshot,
    cites::CiteStyle,
    citing::{LIST, with_json},
    field::{Field, field_items},
    fresh::Moved,
    model::{Group, Para, Props},
    order,
    sources::chance,
    store::Item,
    xml::El,
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use write_cite::Cite;

const SCHEMA: &str = "https://github.com/citation-style-language/schema/raw/master/csl-citation.json";
const CITATION: &str = "ADDIN ZOTERO_ITEM CSL_CITATION";

/// A few letters and digits that tell one thing from others in the same document.
pub(crate) fn token() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
    let mut left = chance();
    let letter = |_| {
        let at = left % LETTERS.len() as u64;
        left /= LETTERS.len() as u64;
        char::from(LETTERS[at as usize])
    };
    (0..8).map(letter).collect()
}

impl Snapshot {
    /// Whether a citation can stand at a place: in the text itself, or in a note.
    pub fn takes_citations(&self, pos: Pos) -> bool {
        self.body().para(pos.para).is_some() || self.note_with(pos.para).is_some()
    }

    /// What a document says about a source: as some citation has it, or as it is kept.
    fn cited_item(&self, key: &str) -> Option<Value> {
        let own = |c: &InText| c.citation.cites.iter().position(|cite| cite.id == key).map(|n| c.items[n].clone());
        self.citations().iter().find_map(own)
    }
}

/// The part of a citation about one source, as it is written. `item` is what there was about it.
fn written(mut item: Value, cite: &Cite) -> Value {
    let Some(map) = item.as_object_mut() else { return item };
    let mut put = |name: &str, value: Option<Value>| match value {
        Some(v) => drop(map.insert(name.into(), v)),
        None => drop(map.shift_remove(name)),
    };
    let text = |s: &str| Some(s).filter(|s| !s.is_empty()).map(Value::from);
    let locator = cite.locator.as_deref().map(str::trim).filter(|l| !l.is_empty());
    put("locator", locator.map(Value::from));
    put("label", locator.map(|_| cite.label.as_deref().unwrap_or("page").into()));
    put("prefix", text(&cite.prefix));
    put("suffix", text(&cite.suffix));
    put("suppress-author", cite.suppress_author.then_some(json!(true)));
    put("author-only", cite.author_only.then_some(json!(true)));
    item
}

impl Editor<'_> {
    /// What a citation says about its sources. Those that `own` has already stay as they are in all else.
    fn items_for(&self, cites: &[Cite], own: Option<&InText>) -> Result<Vec<Value>> {
        let item = |cite: &Cite| {
            let here = own.and_then(|c| Some(c.items[c.citation.cites.iter().position(|o| o.id == cite.id)?].clone()));
            let kept = || {
                let data = self.kept_source(&cite.id)?;
                Some(json!({ "id": cite.id, "uris": [cite.id], "itemData": data }))
            };
            let item = here.or_else(|| self.snapshot().cited_item(&cite.id)).or_else(kept);
            item.map(|i| written(i, cite)).ok_or_else(|| Error::Edit("that source is not in the document".into()))
        };
        cites.iter().map(item).collect()
    }

    /// Cites sources at a place, and returns where the text goes on. Where citations stand in notes, this makes one,
    /// unless the place is in a note. What the citation says comes when the fields are brought up to date.
    pub fn insert_citation(&mut self, at: Pos, cites: &[Cite]) -> Result<Pos> {
        if !self.snapshot().takes_citations(at) {
            return Err(Error::Edit("only the text itself and its notes can have citations".into()));
        }
        let items = self.items_for(cites, None)?;
        let code = json!({
            "citationID": token(), "properties": { "formattedCitation": "", "plainCitation": "", "noteIndex": 0 },
            "citationItems": items, "schema": SCHEMA
        });
        let notes = self.snapshot().cite_style().and_then(|s| s.notes).filter(|_| self.is_body(at.para));
        self.put_citation(at, &format!("{CITATION} {code}"), notes)
    }

    /// Puts the field of a citation at a place, in a note of its own if it gets one, and returns where the text goes on.
    pub(crate) fn put_citation(&mut self, at: Pos, code: &str, note: Option<NoteKind>) -> Result<Pos> {
        if let Some(kind) = note {
            return self.note_saying(at, kind, &[(code.to_string(), String::new())]);
        }
        let look = self.typing_props(at)?;
        self.insert_items(at, &field_items(code, "", &look, &look))
    }

    /// Makes a note with nothing but these fields, by their codes and what they show, and returns the place after its
    /// mark.
    fn note_saying(&mut self, at: Pos, kind: NoteKind, fields: &[(String, String)]) -> Result<Pos> {
        let mut to = self.insert_note(at, kind, None)?;
        let look = Props::default();
        for (n, (code, shown)) in fields.iter().enumerate() {
            if n > 0 {
                to = self.insert_text(to, " ", Some(&look))?;
            }
            to = self.insert_items(to, &field_items(code, shown, &look, &look))?;
        }
        Ok(Pos { at: at.at + 1, ..at })
    }

    /// Lets a citation cite other sources, or the same ones in another way. Without any it goes.
    pub fn change_citation(&mut self, c: &InText, cites: &[Cite], moved: &mut Vec<Moved>) -> Result<()> {
        if cites.is_empty() {
            return self.take_citation(&c.field, moved);
        }
        let mut code = c.code.clone();
        code["citationItems"] = Value::Array(self.items_for(cites, Some(c))?);
        // The text that the writer gave it was for what it said before.
        forget_text(&mut code);
        self.set_citation_code(c, &code, moved)
    }

    fn set_citation_code(&mut self, c: &InText, code: &Value, moved: &mut Vec<Moved>) -> Result<()> {
        self.set_code(c.field.range.start.para, &c.field.within(), &with_json(&c.field.code, code), moved)
    }

    /// Takes a citation out of the text, with the blank before it.
    fn take_citation(&mut self, f: &Field<Pos>, moved: &mut Vec<Moved>) -> Result<()> {
        let p = self.para(f.range.start.para)?;
        let from = blank_before(&p, f.range.start.at);
        let to = self.delete_in(p.id, from..f.range.end.at)?;
        moved.push(Moved::Text { at: Pos { para: p.id, at: from }, old: f.range.end.at - from, new: to - from });
        Ok(())
    }

    /// Gives a citation a text that the writer wrote, which it keeps whatever changes. Without one it says again what
    /// its style wants.
    pub fn set_citation_text(&mut self, c: &InText, words: Option<&str>, moved: &mut Vec<Moved>) -> Result<()> {
        let mut code = c.code.clone();
        if let Some(words) = words {
            code["properties"]["dontUpdate"] = json!(true);
            let f = &c.field;
            let look = self.para(f.range.start.para)?.run_at(f.result.start.at).map(|r| r.props.clone());
            let len = f.result.end.at - f.result.start.at;
            self.replace_text(f.result.start, f.result.end.at, words, look.as_ref())?;
            moved.push(Moved::Text { at: f.result.start, old: len, new: words.chars().count() });
        } else {
            forget_text(&mut code);
        }
        self.set_citation_code(c, &code, moved)
    }

    /// Changes what is known about a source, also in all citations that name it.
    pub fn change_source(&mut self, key: &str, data: &Map<String, Value>, moved: &mut Vec<Moved>) -> Result<()> {
        let kept = self.kept_source(key).is_some();
        if kept {
            self.keep_source(key, data)?;
        }
        let all = self.snapshot().citations();
        let cited = |c: &&InText| c.citation.cites.iter().any(|cite| cite.id == key);
        if !kept && !all.iter().any(|c| cited(&c)) {
            return Err(Error::Edit("that source is not in the document".into()));
        }
        for c in all.iter().rev().filter(cited) {
            let mut items = c.items.clone();
            for (item, _) in items.iter_mut().zip(&c.citation.cites).filter(|(_, cite)| cite.id == key) {
                let id = item["itemData"].get("id").or(item.get("id")).cloned();
                let mut data = data.clone();
                data.insert("id".into(), id.unwrap_or_else(|| key.into()));
                item["itemData"] = Value::Object(data);
            }
            let mut code = c.code.clone();
            code["citationItems"] = Value::Array(items);
            self.set_citation_code(c, &code, moved)?;
        }
        Ok(())
    }

    /// Puts a list of all that is cited at a place in the text, between paragraphs, below a title if it gets one. Its
    /// entries come when the fields are brought up to date.
    pub fn insert_source_list(&mut self, at: Pos, title: Option<&str>, moved: &mut Vec<Moved>) -> Result<()> {
        let code = json!({ "uncited": [], "omitted": [], "custom": [] });
        self.put_source_list(at, title, &format!("{LIST} {code} CSL_BIBLIOGRAPHY"), moved)
    }

    pub(crate) fn put_source_list(
        &mut self,
        at: Pos,
        title: Option<&str>,
        code: &str,
        moved: &mut Vec<Moved>,
    ) -> Result<()> {
        let room = self.make_room(at, false, moved)?;
        let mut xml = String::new();
        if let Some(title) = title {
            // Such a title has no number, but the table of contents has it.
            let style = self.usual_style("heading 1")?.map(|s| El::new("w:pStyle").with("w:val", &*s).to_string());
            let props = Props::default().with("pStyle", style.as_deref());
            let props = props.with("numPr", Some(&crate::lists::list_props(0, 0)));
            let run = El::new("w:r").child(El::new("w:t").with("xml:space", "preserve").text_child(title));
            xml = format!("<w:p><w:pPr>{}</w:pPr>{run}</w:p>", order::join(&props, order::PPR));
        }
        let head = self.insert_xml(at.para, room.after, &(xml + "<w:p/>"))?.pop();
        let Some(head) = head else { return Err(Error::Edit("there is no place for a list".into())) };
        let look = Props::default();
        let field = field_items(code, "", &look, &look);
        let end = self.insert_items(Pos { para: head, at: 0 }, &field)?;
        self.fill_room(at, room, end, moved)
    }

    /// Writes citations in another style from now on. Where that wants them in notes, or no longer does, they move.
    pub fn change_cite_style(&mut self, style: &CiteStyle, moved: &mut Vec<Moved>) -> Result<()> {
        self.set_cite_style(style)?;
        let snap = self.snapshot().clone();
        let all = snap.citations();
        self.place_citations(&snap, &all, style.notes, moved)
    }

    /// Moves these citations into notes of a kind, or into the text.
    pub(crate) fn place_citations(
        &mut self,
        snap: &Snapshot,
        all: &[InText],
        notes: Option<NoteKind>,
        moved: &mut Vec<Moved>,
    ) -> Result<()> {
        match notes {
            None => self.cite_in_text(snap, all, moved),
            Some(kind) => {
                let inside = |c: &InText| snap.note_with(c.field.range.start.para).filter(|n| n.kind != kind);
                let other: Vec<NoteRef> = all.iter().filter_map(inside).collect();
                self.convert_notes(&other)?;
                for c in all.iter().rev().filter(|c| c.citation.note == 0) {
                    self.cite_in_note(c, kind, moved)?;
                }
                Ok(())
            }
        }
    }

    /// Moves a citation from the text into a note, whose mark comes after what ends the sentence.
    fn cite_in_note(&mut self, c: &InText, kind: NoteKind, moved: &mut Vec<Moved>) -> Result<()> {
        let f = &c.field;
        let p = self.para(f.range.start.para)?;
        if p.struck(f.range.start.at) {
            return Ok(());
        }
        let follows = p.seen_in(f.range.end.at..p.len());
        let ends = follows.iter().take_while(|(_, c)| ".,;:!?".contains(*c)).last().map_or(f.range.end.at, |s| s.0 + 1);
        let quotes = p.seen_in(ends..p.len()).into_iter().take_while(|(_, c)| "”’\"»".contains(*c)).last();
        let at = Pos { para: p.id, at: quotes.map_or(ends, |s| s.0 + 1) };
        self.note_saying(at, kind, &[(f.code.clone(), p.plain_in(f.result.start.at..f.result.end.at))])?;
        moved.push(Moved::Text { at, old: 0, new: 1 });
        self.take_citation(f, moved)
    }

    /// Moves the citations of notes that say nothing else into the text.
    fn cite_in_text(&mut self, snap: &Snapshot, all: &[InText], moved: &mut Vec<Moved>) -> Result<()> {
        let mut inside: HashMap<NoteRef, Vec<&InText>> = HashMap::new();
        for c in all.iter().filter(|c| c.citation.note > 0) {
            inside.entry(snap.note_with(c.field.range.start.para).expect("it has a number")).or_default().push(c);
        }
        for p in snap.body().paras() {
            let marks: Vec<_> = NoteRef::all_in(p).filter(|(_, _, own)| !own).collect();
            for (at, note, _) in marks.into_iter().rev().filter(|(at, ..)| !p.struck(*at)) {
                let Some(cites) = inside.get(&note).filter(|c| snap.note(&note).is_some_and(|g| only_cites(g, c)))
                else {
                    continue;
                };
                // Before the mark comes what ends the sentence.
                let before = p.seen_in(0..at);
                let ends = before.iter().rev().take_while(|(_, c)| ".,;:".contains(*c)).last().map_or(at, |s| s.0);
                let look =
                    p.run_at(at).map(|r| r.props.with("rStyle", None).with("vertAlign", None)).unwrap_or_default();
                let mut items = Vec::new();
                let mut last = before.iter().take_while(|s| s.0 < ends).last().map(|s| s.1);
                for c in cites {
                    if last.is_some_and(|c| !c.is_whitespace()) {
                        items.push(Item::letter(' ', &look));
                    }
                    let f = &c.field;
                    let shown = snap.para(f.range.start.para).map(|p| p.plain_in(f.result.start.at..f.result.end.at));
                    items.extend(field_items(&f.code, &shown.unwrap_or_default(), &look, &look));
                    last = Some(')');
                }
                self.delete_in(p.id, at..at + 1)?;
                moved.push(Moved::Text { at: Pos { para: p.id, at }, old: 1, new: 0 });
                let to = Pos { para: p.id, at: ends };
                self.insert_items(to, &items)?;
                moved.push(Moved::Text { at: to, old: 0, new: items.len() });
            }
        }
        Ok(())
    }
}

/// Takes all that a citation says about its text out of its code, so that it gets the one that its style wants.
fn forget_text(code: &mut Value) {
    if let Some(props) = code["properties"].as_object_mut() {
        for name in ["dontUpdate", "custom", "formattedCitation", "plainCitation"] {
            props.shift_remove(name);
        }
    }
}

/// Where the blank before a place begins, if one ends there and does not begin the paragraph.
fn blank_before(p: &Para, at: usize) -> usize {
    let before = p.seen_in(0..at);
    match before.last() {
        Some((n, ' ' | '\u{a0}')) if before.len() > 1 && n + 1 == at => *n,
        _ => at,
    }
}

/// Whether a note says nothing but what some citations say.
fn only_cites(note: &Group, cites: &[&InText]) -> bool {
    let is_cited = |p: &Para, at: usize| {
        let of = |c: &&InText| c.field.range.start.para == p.id;
        cites.iter().filter(|c| of(c)).any(|c| (c.field.range.start.at..c.field.range.end.at).contains(&at))
    };
    let mut seen = note.paras().into_iter().flat_map(|p| p.seen_in(0..p.len()).into_iter().map(move |s| (p, s)));
    seen.all(|(p, (at, c))| is_cited(p, at) || c.is_whitespace() || c == '.' || at < p.note_head())
}
