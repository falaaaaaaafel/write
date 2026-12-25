//! What is known about one source, to be typed in or put right.
use crate::{
    act::Act,
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, line, text_box},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use serde_json::{Map, Value, json};
use std::{cell::RefCell, rc::Rc};
use write_cite::{Cite, Item, Name, doi_in, parse_date};

/// What is written in a box.
#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Text,
    Names,
    Date,
}

/// A field as styles call it, and as the form does.
type Known = (&'static str, &'static str);

/// All fields that the form can show, with what they hold and an example.
const FIELDS: &[(&str, Holds, &str)] = &[
    ("title", Holds::Text, ""),
    ("author", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("editor", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("translator", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("director", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("interviewer", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("recipient", Holds::Names, "Poe, Edgar Allan; Lee, Harper"),
    ("issued", Holds::Date, "2024-05-17 or 2024"),
    ("container-title", Holds::Text, ""),
    ("event-title", Holds::Text, ""),
    ("genre", Holds::Text, "PhD thesis"),
    ("number", Holds::Text, ""),
    ("volume", Holds::Text, "12"),
    ("issue", Holds::Text, "3"),
    ("section", Holds::Text, ""),
    ("edition", Holds::Text, "2"),
    ("version", Holds::Text, "1.2"),
    ("page", Holds::Text, "15–28"),
    ("publisher", Holds::Text, ""),
    ("publisher-place", Holds::Text, "Jakarta"),
    ("event-place", Holds::Text, "Jakarta"),
    ("authority", Holds::Text, ""),
    ("collection-title", Holds::Text, ""),
    ("archive", Holds::Text, ""),
    ("DOI", Holds::Text, "10.1000/182"),
    ("ISBN", Holds::Text, ""),
    ("URL", Holds::Text, "https://example.org"),
    ("accessed", Holds::Date, "2024-05-17"),
    ("language", Holds::Text, "en"),
    ("note", Holds::Text, ""),
];

/// What a field is called where a kind has no name of its own for it.
const NAMES: &[Known] = &[
    ("title", "Title"),
    ("author", "Authors"),
    ("editor", "Editors"),
    ("translator", "Translators"),
    ("director", "Directors"),
    ("interviewer", "Interviewers"),
    ("recipient", "Recipients"),
    ("issued", "Date"),
    ("container-title", "Published in"),
    ("event-title", "Event"),
    ("genre", "Kind"),
    ("number", "Number"),
    ("volume", "Volume"),
    ("issue", "Issue"),
    ("section", "Section"),
    ("edition", "Edition"),
    ("version", "Version"),
    ("page", "Pages"),
    ("publisher", "Publisher"),
    ("publisher-place", "Place"),
    ("event-place", "Place of the event"),
    ("authority", "Issued by"),
    ("collection-title", "Series"),
    ("archive", "Archive"),
    ("DOI", "DOI"),
    ("ISBN", "ISBN"),
    ("URL", "Address"),
    ("accessed", "Seen on"),
    ("language", "Language"),
    ("note", "Note"),
];

/// The kinds of sources, each with its fields besides the title, the authors and the date. A field with another name
/// than usual has it after “=”.
const KINDS: &[(&str, &str, &str)] = &[
    ("article-journal", "Journal article", "container-title=Journal volume issue page DOI URL"),
    ("book", "Book", "editor edition volume publisher publisher-place ISBN DOI URL"),
    (
        "chapter",
        "Chapter in a book",
        "container-title=Book editor edition volume page publisher publisher-place ISBN DOI",
    ),
    ("thesis", "Thesis", "genre publisher=University publisher-place URL"),
    ("webpage", "Web page", "container-title=Website URL accessed"),
    ("report", "Report", "number publisher=Institution publisher-place DOI URL"),
    (
        "paper-conference",
        "Conference paper",
        "container-title=Proceedings event-title=Conference event-place page publisher DOI URL",
    ),
    ("article-newspaper", "Newspaper article", "container-title=Newspaper page publisher-place URL accessed"),
    ("article-magazine", "Magazine article", "container-title=Magazine volume issue page URL accessed"),
    ("article", "Preprint", "publisher=Repository number DOI URL"),
    ("legislation", "Law", "number container-title=Gazette volume page authority URL"),
    ("regulation", "Regulation", "number container-title=Gazette volume page authority URL"),
    ("legal_case", "Court decision", "number container-title=Reporter volume page authority=Court URL"),
    ("bill", "Bill", "number container-title=Gazette volume page authority URL"),
    ("treaty", "Treaty", "container-title=Published&in volume page URL"),
    (
        "entry-encyclopedia",
        "Encyclopedia entry",
        "container-title=Encyclopedia editor edition volume page publisher URL accessed",
    ),
    (
        "entry-dictionary",
        "Dictionary entry",
        "container-title=Dictionary editor edition volume page publisher URL accessed",
    ),
    ("dataset", "Dataset", "version publisher DOI URL"),
    ("software", "Software", "version publisher DOI URL"),
    ("standard", "Standard", "number publisher=Organization URL"),
    ("patent", "Patent", "number authority=Office URL"),
    ("motion_picture", "Film or video", "director publisher=Studio URL accessed"),
    ("broadcast", "Radio or television", "container-title=Program number publisher=Station URL accessed"),
    ("song", "Recording", "container-title=Album publisher=Label URL"),
    ("speech", "Talk", "event-title event-place genre URL"),
    ("interview", "Interview", "interviewer container-title=Published&in genre URL accessed"),
    ("personal_communication", "Letter or message", "recipient genre archive"),
    ("post-weblog", "Blog post", "container-title=Blog URL accessed"),
    ("post", "Post", "container-title=Site genre URL accessed"),
    ("manuscript", "Manuscript", "genre archive publisher-place URL"),
    ("map", "Map", "edition publisher publisher-place URL"),
    ("document", "Other document", "publisher number URL accessed"),
];

/// A field in the form.
struct Asked {
    /// As styles call it.
    name: &'static str,
    label: SharedString,
    holds: Holds,
    field: Entity<Field>,
    /// The text that was in it at first.
    was: String,
    _watch: Subscription,
}

pub struct EditSourceForm {
    key: Rc<RefCell<Option<String>>>,
    cites: Option<Vec<Cite>>,
    data: Map<String, Value>,
    kind: Entity<Combo>,
    fields: Vec<Asked>,
    /// Which of them show, in this order.
    seen: Vec<usize>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for EditSourceForm {}

impl Focusable for EditSourceForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let title = self.fields.iter().find(|f| f.name == "title");
        title.map_or_else(|| self.kind.focus_handle(cx), |f| f.field.focus_handle(cx))
    }
}

/// A name as it is typed: the family name first, and an organization without a comma.
fn name_text(n: &Name) -> String {
    if !n.whole.is_empty() {
        return n.whole.clone();
    }
    let join = |all: &[&str]| all.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let given = join(&[&n.given, &n.dropping]);
    let mut out = join(&[&n.particle, &n.family]);
    out.push_str(", ");
    out.push_str(&given);
    if !n.suffix.is_empty() {
        out.push_str(&format!(", {}", n.suffix));
    }
    out
}

/// The names in a text, as a source has them.
fn names_in(text: &str) -> Value {
    let name = |s: &str| {
        let mut parts = s.splitn(3, ',').map(str::trim);
        let (family, given, suffix) = (parts.next()?, parts.next(), parts.next());
        match (family.is_empty(), given) {
            (true, None) => None,
            (_, None) => Some(json!({ "literal": family })),
            (_, Some(given)) => {
                let mut out = Map::new();
                for (name, text) in [("family", Some(family)), ("given", Some(given)), ("suffix", suffix)] {
                    if let Some(text) = text.filter(|t| !t.is_empty()) {
                        out.insert(name.into(), text.into());
                    }
                }
                (!out.is_empty()).then_some(Value::Object(out))
            }
        }
    };
    text.split(';').filter_map(name).collect()
}

/// What stands in the box of a field.
fn text_of(item: &Item, name: &str, holds: Holds) -> String {
    match holds {
        Holds::Text => item.text(name).unwrap_or_default(),
        Holds::Names => item.names(name).iter().map(name_text).collect::<Vec<_>>().join("; "),
        Holds::Date => item.date(name).map(|d| date_text(&d)).unwrap_or_default(),
    }
}

fn date_text(d: &write_cite::Date) -> String {
    if let Some(said) = &d.said {
        return said.clone();
    }
    let day = |d: &write_cite::Day| match (d.month, d.day) {
        (1..=12, 1..) => format!("{:04}-{:02}-{:02}", d.year, d.month, d.day),
        (1..=12, _) => format!("{:04}-{:02}", d.year, d.month),
        (13..=16, _) => format!("{} {}", ["Spring", "Summer", "Autumn", "Winter"][d.month as usize - 13], d.year),
        _ => d.year.to_string(),
    };
    let circa = if d.circa { "c. " } else { "" };
    match &d.to {
        Some(to) => format!("{circa}{}/{}", day(&d.from), day(to)),
        None => format!("{circa}{}", day(&d.from)),
    }
}

impl EditSourceForm {
    pub fn new(
        desk: Entity<Desk>,
        key: Option<&str>,
        cites: Option<Vec<Cite>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let sources = desk.read(cx).session().borrow().sources();
        let known = sources.into_iter().find(|s| Some(s.key.as_str()) == key).map(|s| s.data);
        let new = || Map::from_iter([("type".to_string(), json!(KINDS[0].0))]);
        let data = known.unwrap_or_else(new);
        let item = Item::read(&Value::Object(data.clone())).unwrap_or(Item(Map::new()));
        let kind = cx.new(|cx| {
            let names = KINDS.iter().map(|k| k.1.into()).collect();
            let mut c = Combo::new("Kind of source", names, false, Leaving::Keeps, w, cx);
            let now = KINDS.iter().find(|k| k.0 == item.kind()).map_or(item.kind().to_string(), |k| k.1.into());
            c.put(now.into(), cx);
            c
        });
        let mut asked = |(name, holds, hint): &(&'static str, Holds, &'static str), cx: &mut Context<Self>| {
            let was = text_of(&item, name, *holds);
            let label = NAMES.iter().find(|n| n.0 == *name).map_or(*name, |n| n.1);
            let field = cx.new(|cx| Field::new(label, hint, w, cx));
            field.update(cx, |f, cx| f.set(&was, cx));
            let watch = cx.subscribe(&field, |_, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => cx.notify(),
            });
            Asked { name, label: label.into(), holds: *holds, field, was, _watch: watch }
        };
        let mut fields = Vec::new();
        for f in FIELDS {
            fields.push(asked(f, cx));
        }
        let watch = vec![
            cx.subscribe(&kind, |f, _, _: &Picked, cx| f.turn(cx)),
            cx.subscribe(&kind, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        let key = Rc::new(RefCell::new(key.map(str::to_string)));
        let mut form = EditSourceForm { key, cites, data, kind, fields, seen: vec![], _watch: watch };
        form.turn(cx);
        form
    }

    /// The kind that is chosen, as styles call it.
    fn now(&self, cx: &App) -> &'static str {
        let name = self.kind.read(cx).value(cx);
        KINDS.iter().find(|k| *k.1 == *name).map_or("", |k| k.0)
    }

    /// Shows the fields that a source of this kind has, and all others that say something.
    fn turn(&mut self, cx: &mut Context<Self>) {
        let now = self.now(cx);
        let own = KINDS.iter().find(|k| k.0 == now).map_or("", |k| k.2);
        let mut seen = Vec::new();
        for word in ["title", "author", "issued"].into_iter().chain(own.split_whitespace()) {
            let (name, label) = word.split_once('=').map_or((word, None), |(n, l)| (n, Some(l)));
            let Some(i) = self.fields.iter().position(|f| f.name == name) else { continue };
            let usual = NAMES.iter().find(|n| n.0 == name).map_or(name, |n| n.1);
            let label: SharedString = label.map_or(usual.into(), |l| l.replace('&', " ").into());
            self.fields[i].label = label.clone();
            self.fields[i].field.update(cx, |f, cx| f.call(label, cx));
            seen.push(i);
        }
        for (i, f) in self.fields.iter().enumerate() {
            if !seen.contains(&i) && !f.field.read(cx).text().is_empty() {
                seen.push(i);
            }
        }
        self.seen = seen;
        cx.notify();
    }

    /// The source as it is in the boxes. What was not changed stays as it came.
    fn asked(&self, cx: &App) -> Result<Map<String, Value>, SharedString> {
        let mut data = self.data.clone();
        let kind = self.now(cx);
        if !kind.is_empty() {
            data.insert("type".into(), kind.into());
        }
        for f in &self.fields {
            let text = f.field.read(cx).text().trim().to_string();
            if text == f.was.trim() {
                continue;
            }
            if text.is_empty() {
                data.shift_remove(f.name);
                continue;
            }
            let value = match f.holds {
                Holds::Names => names_in(&text),
                Holds::Date => parse_date(&text).to_value(),
                Holds::Text if f.name == "DOI" => match doi_in(&text) {
                    Some(doi) => doi.into(),
                    None => return Err("This is not a DOI. One looks like 10.1000/182.".into()),
                },
                Holds::Text => text.into(),
            };
            data.insert(f.name.into(), value);
        }
        let says = |name: &str| data.get(name).is_some_and(|v| !v.is_null() && *v != json!([]) && *v != json!(""));
        if !says("title") && !says("author") {
            return Err("Type a title, or who made it.".into());
        }
        Ok(data)
    }
}

impl Render for EditSourceForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = line("Kind", div().w(px(440.0)).child(self.kind.clone()));
        let lines: Vec<_> = self
            .seen
            .iter()
            .map(|i| {
                let f = &self.fields[*i];
                line(f.label.clone(), text_box(&f.field, w, cx).w(px(440.0))).into_any_element()
            })
            .collect();
        let quiet = div().px(px(14.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(theme().quiet);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(card(None, vec![kind.into_any_element()]))
            .child(card(None, lines))
            .child(quiet.child(
                "Names begin with the family name, and “;” is between them. An organization has no comma in its name.",
            ))
    }
}

impl Form for Entity<EditSourceForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (640.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let data = f.asked(cx)?;
        if data == f.data && f.key.borrow().is_some() {
            return Ok(None);
        }
        let key = f.key.clone();
        Ok(Some(Deed::change(move |s| {
            let known = key.borrow().clone();
            let new = s.put_source(known.as_deref(), &data)?;
            *key.borrow_mut() = Some(new);
            Ok(())
        })))
    }
    fn back(&self, cx: &App) -> Option<Act> {
        let f = self.read(cx);
        let key = f.key.borrow().clone();
        Some(Act::Sources(key, f.cites.clone()))
    }
}
