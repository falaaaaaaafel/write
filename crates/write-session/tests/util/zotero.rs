//! Stands in for Zotero: it says what that says, in the same order, and as its own code does it.
#![allow(dead_code)]
use serde_json::{Value, json};

/// What the writer does in the windows of Zotero.
pub type Doing<'a> = &'a mut dyn FnMut(&mut Zotero) -> Result<(), Cancelled>;

/// The writer closed a window of Zotero.
pub struct Cancelled;

pub struct Zotero<'a> {
    ask: &'a mut dyn FnMut(Value) -> Value,
    /// What it knows about the document: the address of the style, its language, and the kind of notes.
    pub style: Option<(String, i64)>,
}

/// A source in its library, by its number there.
pub fn item(n: u32, name: &str, title: &str, year: u32) -> Value {
    json!({
        "id": n, "uris": [format!("http://zotero.org/users/1/items/ITEM{n}")],
        "itemData": {
            "id": n, "type": "book", "title": title, "author": [{ "family": name, "given": "A." }],
            "issued": { "date-parts": [[year]] }, "publisher": "Wiley"
        }
    })
}

/// The code of a citation, as it writes that.
pub fn citation(items: &[Value], html: &str, plain: &str) -> String {
    let properties = json!({ "formattedCitation": html, "plainCitation": plain, "noteIndex": 0 });
    let code = json!({ "citationID": "abc", "properties": properties, "citationItems": items, "schema": "x" });
    format!("ITEM CSL_CITATION {code}")
}

impl Zotero<'_> {
    /// Does all that it does after somebody asked it for something.
    pub fn run(ask: &mut dyn FnMut(Value) -> Value, doing: Doing) {
        let mut z = Zotero { ask, style: None };
        let document = z.say("Application.getActiveDocument", &[]);
        assert_eq!(document["documentID"], "write");
        assert_eq!(document["outputFormat"], "html");
        let data = z.say("Document.getDocumentData", &["write".into()]);
        let data = data.as_str().unwrap();
        if !data.is_empty() {
            // It refuses documents with fields that it does not know.
            assert!(data.contains(r#"<pref name="fieldType" value="Http"/>"#), "{data}");
            let after = |name: &str| data.split_once(name)?.1.split_once('"').map(|r| r.0.to_string());
            let notes = after(r#"name="noteType" value=""#).map_or(0, |n| n.parse().unwrap());
            let style = data.split_once("<style").and_then(|s| s.1.split_once(" id=\"")).map(|s| s.1);
            z.style = Some((style.and_then(|s| s.split_once('"')).unwrap().0.into(), notes));
        }
        let _ = doing(&mut z);
        let (style, notes) = z.style.clone().unwrap_or_default();
        let data = format!(
            "<data data-version=\"3\" zotero-version=\"9.0\"><session id=\"S1\"/><style id=\"{style}\" locale=\"en-US\" \
             hasBibliography=\"1\" bibliographyStyleHasBeenSet=\"1\"/><prefs>{}</prefs></data>",
            if style.is_empty() {
                String::new()
            } else {
                format!(r#"<pref name="fieldType" value="Http"/><pref name="noteType" value="{notes}"/>"#)
            }
        );
        z.say("Document.setDocumentData", &["write".into(), data.into()]);
        z.say("Document.activate", &["write".into()]);
        z.say("Document.complete", &["write".into()]);
    }

    pub fn say(&mut self, command: &str, args: &[Value]) -> Value {
        (self.ask)(json!({ "command": command, "arguments": args }))
    }

    /// Asks for a style if the document has none, as it does before anything else.
    pub fn with_style(&mut self, id: &str, notes: i64) {
        self.style.get_or_insert((id.into(), notes));
    }

    pub fn fields(&mut self) -> Vec<Value> {
        self.say("Document.getFields", &["write".into(), "Http".into()]).as_array().unwrap().clone()
    }

    pub fn set(&mut self, id: &Value, html: &str, code: &str) {
        self.say("Field.setText", &["write".into(), id.clone(), html.into(), true.into()]);
        self.say("Field.setCode", &["write".into(), id.clone(), code.into()]);
    }

    /// The field at the caret, or a new one.
    pub fn field(&mut self, in_note: bool) -> Value {
        assert_eq!(self.say("Document.canInsertField", &["write".into(), "Http".into()]), true);
        let here = self.say("Document.cursorInField", &["write".into(), "Http".into()]);
        if !here.is_null() {
            return here;
        }
        let note = if in_note { self.style.as_ref().unwrap().1 } else { 0 };
        let new = self.say("Document.insertField", &["write".into(), "Http".into(), note.into()]);
        self.say("Field.setCode", &["write".into(), new["id"].clone(), "TEMP".into()]);
        new
    }

    /// Cites something at the caret, or lets the citation there cite it.
    pub fn cite(&mut self, items: &[Value], html: &str, plain: &str) -> Value {
        let field = self.field(true);
        let there = self.fields();
        assert!(there.iter().any(|f| f["id"] == field["id"]), "{there:?}");
        self.set(&field["id"], html, &citation(items, html, plain));
        field
    }

    /// Puts a list of sources at the caret, or writes the one that there is anew.
    pub fn list(&mut self, html: &str) {
        let there = self.fields();
        let list = there.into_iter().find(|f| f["code"].as_str().unwrap().starts_with("BIBL"));
        let list = list.unwrap_or_else(|| self.field(false));
        let id = list["id"].clone();
        // It lets go of a list that says nothing, also of one that is only now made.
        if list["text"].as_str().unwrap().trim().is_empty() {
            self.say("Field.removeCode", &["write".into(), id]);
            return;
        }
        self.say("Field.setCode", &["write".into(), id.clone(), "{}".into()]);
        let code = r#"BIBL {"uncited":[],"omitted":[],"custom":[]} CSL_BIBLIOGRAPHY"#;
        self.say("Field.setCode", &["write".into(), id.clone(), code.into()]);
        self.say(
            "Document.setBibliographyStyle",
            &["write".into(), (-720).into(), 720.into(), 480.into(), 240.into(), json!([]), 0.into()],
        );
        self.say("Field.setText", &["write".into(), id, html.into(), true.into()]);
    }
}
