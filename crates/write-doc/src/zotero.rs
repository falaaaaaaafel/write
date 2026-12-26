//! Lets a Zotero that runs on the same computer work on the citations of a document, as it does with Word.
//!
//! Zotero leads: it asks for the fields of the document one after the other, shows its own windows, and tells what each
//! field is to say. Nothing of that changes the document until it is through.
use crate::{
    Editor, Error, NoteKind, NoteRef, Pos, Result, Snapshot,
    cites::{BEGIN, Met, Prefs, met_in, of_zotero},
    citing::{LIST, Order, Place, with_json},
    field::Field,
    fresh::Moved,
    model::NodeId,
    refs::Host,
};
use serde_json::{Value, json};
use std::{collections::HashMap, ops::Range};
use write_cite::{Display, Entry, Run, Shape, entries_from_html, from_html, from_rtf, to_html, to_rtf};

/// What Zotero is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Errand {
    /// To cite something at the caret, or to change the citation there.
    Cite,
    /// To put a list of sources at the caret, or to change the one that there is.
    Sources,
    /// To choose the style.
    Style,
    /// To bring all citations up to date with its library.
    Refresh,
}

impl Errand {
    /// The name that Zotero has for it.
    pub fn command(self) -> &'static str {
        match self {
            Errand::Cite => "addEditCitation",
            Errand::Sources => "addEditBibliography",
            Errand::Style => "setDocPrefs",
            Errand::Refresh => "refresh",
        }
    }
}

/// The answers that one can give to a question of Zotero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answers {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
}

impl Answers {
    /// Their names, with the numbers that they have. The first is the usual one, and nothing at all is the last.
    pub fn all(self) -> &'static [(&'static str, i64)] {
        match self {
            Answers::Ok => &[("OK", 0)],
            Answers::OkCancel => &[("OK", 1), ("Cancel", 0)],
            Answers::YesNo => &[("Yes", 1), ("No", 0)],
            Answers::YesNoCancel => &[("Yes", 2), ("No", 1), ("Cancel", 0)],
        }
    }
}

/// What comes of something that Zotero said.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// It gets this answer.
    Say(Value),
    /// It wants to be asked on, after the window of the document has come to the front.
    Front,
    /// It wants an answer from the writer, whose number it gets.
    Ask { text: String, answers: Answers },
    /// It wants to be asked on, after the writer sees this part of the text.
    Show(Range<Pos>),
    /// It is through, and gets no answer.
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Stays,
    /// Its text stays without it.
    Unlinked,
    Gone,
}

/// A field of Zotero in a document.
struct Found {
    place: Place,
    field: Field<Pos>,
    /// The box that it is in.
    host: Option<Host>,
    text: String,
}

/// A field, with what Zotero said about it.
#[derive(Clone, Debug)]
struct Told {
    /// Where it is in the document. `None` for a new one.
    field: Option<Field<Pos>>,
    host: Option<Host>,
    place: Place,
    /// The note that it is in.
    note: Option<NoteRef>,
    /// Where it is to be: in a note of its own, or in the text.
    into: Option<Option<NoteKind>>,
    code: String,
    /// The code that it has in the document. Zotero empties some before it tells them the same again.
    was: String,
    text: String,
    /// What it is to show, if Zotero told that.
    html: Option<String>,
    fate: Fate,
}

impl Told {
    fn is_changed(&self) -> bool {
        self.code != self.was
    }

    fn is_list(&self) -> bool {
        self.code.starts_with(LIST)
    }
}

/// A conversation with Zotero about a document.
#[derive(Clone, Debug)]
pub struct Talk {
    snap: Snapshot,
    /// Where something new goes.
    at: Option<Pos>,
    /// The field that the caret is in.
    here: Option<usize>,
    fields: Vec<Told>,
    /// The places of the notes that there are.
    notes: Vec<(Place, NoteRef)>,
    prefs: Option<Prefs>,
    new_prefs: Option<Prefs>,
    shape: Option<Shape>,
}

/// The kind of field that Zotero has for those who talk with it this way, and the one that is in documents.
const FIELDS: [&str; 2] = ["Http", "Field"];
/// What a new field says until Zotero tells more.
const EMPTY: &str = "TEMP";
/// What a new field shows until then. Zotero lets go of a list that shows nothing, also of a new one.
const UNTOLD: &str = "{Updating}";

/// Turns the texts with looks in the code of a field into another form.
fn reworded(code: &str, form: fn(&str) -> String) -> String {
    let (Some(from), Some(to)) = (code.find('{'), code.rfind('}')) else { return code.to_string() };
    let Some(mut json) = code.get(from..=to).and_then(|c| serde_json::from_str::<Value>(c).ok()) else {
        return code.to_string();
    };
    let change = |v: &mut Value| {
        if let Some(text) = v.as_str() {
            *v = json!(form(text));
        }
    };
    if let Some(props) = json.get_mut("properties").and_then(Value::as_object_mut) {
        ["formattedCitation", "custom"].iter().filter_map(|n| props.get_mut(*n).map(change)).for_each(drop);
    }
    if let Some(entries) = json.get_mut("custom").and_then(Value::as_array_mut) {
        entries.iter_mut().filter_map(|e| e.get_mut(1).map(change)).for_each(drop);
    }
    with_json(code, &json)
}

/// The code of a field as Zotero wants to hear it, if it is one of its own.
fn outward(code: &str) -> Option<String> {
    of_zotero(code).map(|code| reworded(code, |rtf| to_html(&from_rtf(rtf))))
}

fn inward(code: &str) -> String {
    format!("{BEGIN}{}", reworded(code.trim(), |html| to_rtf(&from_html(html))))
}

fn refused(why: &str) -> Turn {
    Turn::Say(json!({ "error": "Alert", "message": why, "stack": "" }))
}

impl Snapshot {
    /// All fields of Zotero in the text and in notes, in the order in which one reads them.
    fn zotero_fields(&self, order: &Order) -> Vec<Found> {
        let mut all = self.body().fields();
        for note in self.all_notes().values() {
            let paras = note.paras();
            let inside = paras.iter().filter(|p| p.has_fields());
            all.extend(inside.flat_map(|p| p.fields().into_iter().map(|f| f.of_para(p.id))));
        }
        let ours = |f: &Field<Pos>| of_zotero(&f.code).is_some();
        let found = |field: Field<Pos>| {
            let (place, text) = (order.place(field.range.start)?, self.shown_by(&field));
            Some(Found { place, field, host: None, text })
        };
        let mut out: Vec<_> = all.into_iter().filter(ours).filter_map(found).collect();
        for p in self.body().paras() {
            for (at, met) in met_in(p) {
                let Met::Box(paras) = met else { continue };
                let at = Pos { para: p.id, at };
                let Some(place) = order.place(at) else { continue };
                for (nth, q) in paras.iter().enumerate() {
                    out.extend(q.fields().into_iter().map(|f| f.of_para(q.id)).filter(ours).map(|field| {
                        let text = q.plain_in(field.within().result);
                        Found { place, field, host: Some(Host { at, nth }), text }
                    }));
                }
            }
        }
        out.sort_by_key(|f| (f.place, f.host.map(|h| h.nth), f.field.range.start.at));
        out
    }

    /// The text of what a field shows.
    fn shown_by(&self, f: &Field<Pos>) -> String {
        let (from, to) = (f.result.start, f.result.end);
        if from.para == to.para {
            return self.para(from.para).map(|p| p.plain_in(from.at..to.at)).unwrap_or_default();
        }
        let paras = self.body().paras();
        let rest = paras.iter().skip_while(|p| p.id != from.para);
        let count = rest.clone().take_while(|p| p.id != to.para).count() + 1;
        let part = |p: &&std::sync::Arc<crate::model::Para>| {
            let start = if p.id == from.para { from.at } else { 0 };
            p.plain_in(start..if p.id == to.para { to.at } else { p.len() })
        };
        rest.take(count).map(part).collect::<Vec<_>>().join("\n")
    }

    /// Whether the citations are bookmarks, as Zotero makes them for programs that have no fields.
    pub fn cites_with_bookmarks(&self) -> bool {
        self.cite_prefs().is_some_and(|p| p.field_type().as_deref() == Some("Bookmark"))
    }
}

impl Talk {
    /// Begins to talk. Something new goes to `at`, if that is a place for it. `here` is the citation at the caret.
    pub fn new(snap: &Snapshot, errand: Errand, at: Option<Pos>, here: Option<&Field<Pos>>) -> Talk {
        let order = Order::of(snap);
        let fields = snap.zotero_fields(&order);
        let told = |f: Found| {
            let Found { place, field, host, text } = f;
            let code = outward(&field.code)?;
            let note = order.note_with(field.range.start.para);
            let (fate, field) = (Fate::Stays, Some(field));
            let was = code.clone();
            Some(Told { field, host, place, note, into: None, code, was, text, html: None, fate })
        };
        let fields: Vec<Told> = fields.into_iter().filter_map(told).collect();
        let is_here = |t: &Told| {
            let Some(f) = &t.field else { return false };
            let is_list = f.range.start.para != f.range.end.para || t.is_list();
            match (is_list, here) {
                // A list is where its lines are.
                (true, _) => {
                    let place = |pos: Pos| order.place(pos);
                    at.is_some_and(|at| (place(f.range.start)..=place(f.range.end)).contains(&place(at)))
                }
                (_, Some(here)) => errand == Errand::Cite && here.range == f.range,
                _ => false,
            }
        };
        let here = fields.iter().position(is_here);
        let prefs = snap.cite_prefs().filter(|p| p.style().is_some_and(|s| !s.id.is_empty()));
        let (snap, notes) = (snap.clone(), order.notes());
        Talk { snap, at, here, fields, notes, prefs, new_prefs: None, shape: None }
    }

    /// The numbers of the notes that the fields are in. In the text it is 0.
    fn numbers(&self) -> Vec<u32> {
        // What becomes of the notes that there are.
        let mut into: HashMap<&NoteRef, Option<NoteKind>> = HashMap::new();
        for t in self.fields.iter().filter(|t| t.fate == Fate::Stays) {
            if let (Some(note), Some(kind)) = (&t.note, t.into) {
                into.insert(note, kind);
            }
        }
        let kept = |(place, note): &(Place, NoteRef)| {
            let kind = into.get(note).copied().unwrap_or(Some(note.kind))?;
            Some((*place, 1, kind, Err(note.clone())))
        };
        let new = |(n, t): (usize, &Told)| Some((t.place, 0, t.into?.filter(|_| t.note.is_none())?, Ok(n)));
        let mut marks: Vec<_> = self.notes.iter().filter_map(kept).collect();
        marks.extend(self.fields.iter().enumerate().filter(|t| t.1.fate == Fate::Stays).filter_map(new));
        marks.sort_by_key(|m| (m.0, m.1));
        let mut counts: HashMap<NoteKind, u32> = HashMap::new();
        let mut numbers: HashMap<std::result::Result<usize, NoteRef>, u32> = HashMap::new();
        for (_, _, kind, whose) in marks {
            let count = counts.entry(kind).or_default();
            *count += 1;
            numbers.insert(whose, *count);
        }
        let number = |(n, t): (usize, &Told)| {
            let whose = t.note.clone().map_or(Ok(n), Err);
            numbers.get(&whose).copied().unwrap_or(0)
        };
        self.fields.iter().enumerate().map(number).collect()
    }

    fn tell(&self, n: usize, number: u32) -> Value {
        let t = &self.fields[n];
        json!({ "id": format!("field{n}"), "code": t.code, "text": t.text, "noteIndex": number, "adjacent": false })
    }

    /// Hears what Zotero says next.
    pub fn hear(&mut self, said: &Value) -> Turn {
        let command = said["command"].as_str().unwrap_or_default();
        let args = &said["arguments"];
        let nothing = Turn::Say(Value::Null);
        if let Some(what) = command.strip_prefix("Field.") {
            let n = args[1].as_str().and_then(|id| id.strip_prefix("field")?.parse::<usize>().ok());
            let Some(t) = n.and_then(|n| self.fields.get_mut(n)) else {
                return refused("Write does not have that field any more.");
            };
            match what {
                "setCode" => {
                    let code = args[2].as_str().unwrap_or_default();
                    t.code = code.to_string();
                }
                "setText" => {
                    let html = args[2].as_str().unwrap_or_default();
                    t.text = from_html(html).into_iter().map(|r| r.text).collect();
                    t.html = Some(html.to_string());
                }
                // One in a box can only say something else.
                "delete" | "removeCode" if t.host.is_some() => {}
                "delete" => t.fate = Fate::Gone,
                "removeCode" => t.fate = Fate::Unlinked,
                "select" => {
                    let range = t.host.map(|h| h.at..h.at).or(t.field.as_ref().map(|f| f.range.clone()));
                    return range.map_or(nothing, Turn::Show);
                }
                _ => return refused("Write can’t do that with a field."),
            }
            return nothing;
        }
        match command {
            "Application.getActiveDocument" => Turn::Say(json!({
                "documentID": "write", "outputFormat": "html", "supportedNotes": ["footnotes", "endnotes"],
                "supportsImportExport": false, "supportsTextInsertion": false, "supportsCitationMerging": false,
                "processorName": "Write"
            })),
            "Document.getDocumentData" => Turn::Say(self.data()),
            "Document.setDocumentData" => {
                let text = args[1].as_str().unwrap_or_default();
                // Without a style nothing was chosen yet.
                let chosen = |p: &Prefs| p.field_type().is_some() && p.style().is_some_and(|s| s.id.contains(':'));
                self.new_prefs = Prefs::read(text).filter(chosen).map(|mut p| {
                    p.set_field_type(FIELDS[1]);
                    p
                });
                nothing
            }
            "Document.activate" => Turn::Front,
            "Document.canInsertField" => Turn::Say(json!(self.at.is_some())),
            "Document.cursorInField" => {
                let here = self.here.filter(|n| self.fields[*n].fate == Fate::Stays);
                Turn::Say(here.map_or(Value::Null, |n| self.tell(n, self.numbers()[n])))
            }
            "Document.getFields" => {
                let numbers = self.numbers();
                let mut there: Vec<usize> = (0..self.fields.len()).collect();
                there.retain(|n| self.fields[*n].fate == Fate::Stays);
                there.sort_by_key(|n| (self.fields[*n].place, self.fields[*n].field.is_some()));
                Turn::Say(there.into_iter().map(|n| self.tell(n, numbers[n])).collect())
            }
            "Document.insertField" => self.insert(args[2].as_i64().unwrap_or(0)),
            "Document.convert" => {
                let ids: Vec<_> = args[1].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                for (n, id) in ids.iter().enumerate() {
                    let kind = NoteKind::of_zotero(args[3][n].as_i64().unwrap_or(0));
                    let at = id.strip_prefix("field").and_then(|n| n.parse::<usize>().ok());
                    if let Some(t) = at.and_then(|n| self.fields.get_mut(n)).filter(|t| t.host.is_none()) {
                        t.into = Some(kind).filter(|k| *k != t.note.as_ref().map(|n| n.kind));
                    }
                }
                nothing
            }
            "Document.setBibliographyStyle" => {
                let number = |n: usize| args[n].as_f64().unwrap_or(0.0);
                let lines = |n: usize| (number(n) / 240.0).round().clamp(0.0, 10.0) as u32;
                let aligned = args[5].as_array().is_some_and(|tabs| !tabs.is_empty());
                let hanging = number(1) < 0.0 && !aligned;
                self.shape = Some(Shape { hanging, aligned, line: lines(3).max(1), gap: lines(4) });
                nothing
            }
            "Document.displayAlert" => {
                let answers = [Answers::Ok, Answers::OkCancel, Answers::YesNo, Answers::YesNoCancel];
                let answers = args[3].as_u64().and_then(|n| answers.get(n as usize)).copied().unwrap_or(Answers::Ok);
                Turn::Ask { text: args[1].as_str().unwrap_or_default().trim().to_string(), answers }
            }
            "Document.complete" => Turn::Done,
            _ => refused("Write can’t do that yet."),
        }
    }

    /// What Zotero kept with the document.
    fn data(&self) -> Value {
        let Some(mut prefs) = self.new_prefs.clone().or(self.prefs.clone()) else { return json!("") };
        prefs.set_field_type(FIELDS[0]);
        match &prefs {
            Prefs::Xml(_) => json!(prefs.to_string()),
            // It reads the answer twice, and would not know this any more after that.
            Prefs::Json(_) => json!(json!(prefs.to_string()).to_string()),
        }
    }

    fn insert(&mut self, note: i64) -> Turn {
        let place = self.at.and_then(|at| Order::of(&self.snap).place(at));
        let (Some(at), Some(place)) = (self.at, place) else {
            return refused("Citations can only stand in the text and in its notes.");
        };
        let note_here = self.snap.note_with(at.para);
        let into = NoteKind::of_zotero(note).filter(|_| note_here.is_none());
        self.fields.push(Told {
            field: None,
            host: None,
            place,
            note: note_here,
            into: into.map(Some),
            code: EMPTY.into(),
            text: UNTOLD.into(),
            html: None,
            fate: Fate::Stays,
            was: String::new(),
        });
        let n = self.fields.len() - 1;
        Turn::Say(self.tell(n, self.numbers()[n]))
    }

    /// The fields that there will be, in the order in which one reads them.
    fn left(&self) -> Vec<&Told> {
        let is_left = |t: &&Told| t.fate == Fate::Stays && !(t.field.is_none() && t.code == EMPTY);
        let mut out: Vec<&Told> = self.fields.iter().filter(is_left).collect();
        out.sort_by_key(|t| (t.place, t.field.is_some()));
        out
    }

    /// Whether anything is to change.
    pub fn has_news(&self) -> bool {
        let is_new = |t: &&Told| t.field.is_none() || t.is_changed() || t.html.is_some() || t.into.is_some();
        let gone = |t: &Told| t.field.is_some() && t.fate != Fate::Stays;
        self.has_new_prefs() || self.fields.iter().any(gone) || self.left().iter().any(is_new)
    }

    fn has_new_prefs(&self) -> bool {
        let Some(new) = &self.new_prefs else { return false };
        // It counts its own sessions, which says nothing about the document.
        !self.prefs.as_ref().is_some_and(|old| old.is_like(new))
    }
}

impl Editor<'_> {
    /// Gives the fields the codes that Zotero told, makes new ones, and takes away those that it does not want.
    /// Returns where the text goes on after a new one.
    pub fn heed_zotero(&mut self, talk: &Talk, moved: &mut Vec<Moved>) -> Result<Option<Pos>> {
        if talk.has_new_prefs() {
            self.keep_zotero_session(talk)?;
        }
        let mut all: Vec<&Told> = talk.fields.iter().collect();
        all.sort_by_key(|t| (t.place, t.field.is_some()));
        let mut behind = None;
        // From the end on, so that the places of those before stay the same.
        for t in all.into_iter().rev() {
            let Some(f) = &t.field else {
                if t.fate == Fate::Stays && t.code != EMPTY {
                    let to = self.put_new(talk, t, moved)?;
                    behind = Some((to, moved.len()));
                }
                continue;
            };
            if let Some(host) = t.host {
                if t.is_changed() {
                    self.tell_in_box(host, f, Some(&inward(&t.code)), None)?;
                }
                continue;
            }
            let head = f.range.start.para;
            match t.fate {
                Fate::Gone if t.is_list() => {
                    let to = self.remove_contents(f)?;
                    moved.push(Moved::Gone { para: head, to });
                }
                Fate::Gone => {
                    let len = f.range.end.at - f.range.start.at;
                    self.delete(f.range.start, f.range.end)?;
                    moved.push(Moved::Text { at: f.range.start, old: len, new: 0 });
                }
                Fate::Unlinked => self.drop_marks(f, moved)?,
                Fate::Stays if t.is_changed() => {
                    let part = f.first_part(self.para(head)?.len());
                    self.set_code(head, &part, &inward(&t.code), moved)?;
                }
                Fate::Stays => {}
            }
        }
        Ok(behind.map(|(to, n)| Moved::through(&moved[n..], to)))
    }

    /// Keeps the number of the session of Zotero. That is in the codes too, and it takes another one for a document whose
    /// number it does not know. It alone is no reason to change a document.
    pub fn keep_zotero_session(&mut self, talk: &Talk) -> Result<()> {
        talk.new_prefs.as_ref().map_or(Ok(()), |prefs| self.keep_prefs(prefs))
    }

    fn put_new(&mut self, talk: &Talk, t: &Told, moved: &mut Vec<Moved>) -> Result<Pos> {
        let at = talk.at.ok_or_else(|| Error::Edit("there is no place for that field".into()))?;
        if t.is_list() {
            self.put_source_list(at, None, &inward(&t.code), moved)?;
            return Ok(Moved::through(moved, at));
        }
        self.put_citation(at, &inward(&t.code), t.into.flatten())
    }

    /// Takes the marks of a field away and leaves what it shows.
    fn drop_marks(&mut self, f: &Field<Pos>, moved: &mut Vec<Moved>) -> Result<()> {
        for (from, to) in [(f.result.end, f.range.end), (f.range.start, f.result.start)] {
            let mut take = |para: NodeId, range: Range<usize>| -> Result<()> {
                for at in range.rev() {
                    self.take_object(Pos { para, at })?;
                    moved.push(Moved::Text { at: Pos { para, at }, old: 1, new: 0 });
                }
                Ok(())
            };
            if from.para == to.para {
                take(from.para, from.at..to.at)?;
            }
        }
        Ok(())
    }

    /// Lets the fields show what Zotero told, where Write does not work that out itself.
    pub fn say_for_zotero(&mut self, talk: &Talk, moved: &mut Vec<Moved>) -> Result<()> {
        let (snap, knows) = (self.snapshot().clone(), self.snapshot().knows_cite_style());
        let now = snap.zotero_fields(&Order::of(&snap));
        let told = talk.left();
        if now.len() != told.len() {
            return Ok(());
        }
        for (Found { field: f, host, .. }, t) in now.iter().zip(told).rev() {
            let Some(html) = &t.html else { continue };
            if let Some(host) = host {
                self.tell_in_box(*host, f, None, Some(&from_html(html)))?;
            } else if !t.is_list() {
                self.say(f, &from_html(html), moved)?;
            } else if !knows {
                let entry = |runs: Vec<Run>| Entry { id: String::new(), runs };
                let entries: Vec<Entry> = entries_from_html(html).into_iter().map(entry).collect();
                let in_margin = |e: &Entry| e.runs.iter().any(|r| r.display == Some(Display::LeftMargin));
                let aligned = entries.iter().any(in_margin);
                let shape = talk.shape.unwrap_or(Shape { hanging: !aligned, aligned, line: 1, gap: 0 });
                self.show_entries(&snap, f, entries, shape, talk.shape.is_some(), moved)?;
            }
        }
        Ok(())
    }

    /// Moves the citations between the text and notes that Zotero wants elsewhere.
    pub fn move_for_zotero(&mut self, talk: &Talk, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let (now, told) = (snap.zotero_fields(&Order::of(&snap)), talk.left());
        if now.len() != told.len() {
            return Ok(());
        }
        let mut wants: HashMap<Pos, Option<NoteKind>> = HashMap::new();
        for (f, t) in now.into_iter().zip(told) {
            if let Some(into) = t.into.filter(|_| t.field.is_some()) {
                wants.insert(f.field.range.start, into);
            }
        }
        // It wants all of them in the same kind of place.
        let Some(into) = wants.values().next().copied() else { return Ok(()) };
        let mut chosen = snap.citations();
        chosen.retain(|c| wants.get(&c.field.range.start) == Some(&into));
        self.place_citations(&snap, &chosen, into, moved)
    }
}
