//! Citations in a document, in the form that Zotero gives them.
mod util;
use serde_json::{Map, Value, json};
use util::*;
use write_cite::{Citation, Cite};
use write_doc::{CiteStyle, Document, NoteKind, package::Package};

const APA: &str = "http://www.zotero.org/styles/apa";
const CHICAGO: &str = "http://www.zotero.org/styles/chicago-notes-bibliography";

/// What a program put into the properties of a document, in pieces as Word wants them.
fn with_prefs(p: &mut Package, prefs: &str) {
    let property = |(n, text): (usize, &str)| {
        let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        format!(
            "<property fmtid=\"{{D5CDD505-2E9C-101B-9397-08002B2CF9AE}}\" pid=\"{}\" name=\"ZOTERO_PREF_{}\">\
             <vt:lpwstr>{text}</vt:lpwstr></property>",
            n + 3,
            n + 1
        )
    };
    let (a, b) = prefs.split_at(prefs.len().min(255));
    let all: String = [a, b].into_iter().filter(|t| !t.is_empty()).enumerate().map(property).collect();
    let own = "<property fmtid=\"{D5CDD505-2E9C-101B-9397-08002B2CF9AE}\" pid=\"2\" name=\"Department\">\
               <vt:lpwstr>History</vt:lpwstr></property>";
    let xml = format!(
        "<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\" \
         xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">{own}{all}</Properties>"
    );
    let kind = "application/vnd.openxmlformats-officedocument.custom-properties+xml";
    let part = p.add_part("docProps/custom", "xml", kind, xml.into_bytes()).unwrap();
    p.add_rel("", "custom-properties", &part, false).unwrap();
}

fn unescape(xml: &str) -> String {
    xml.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// What another program would read from the properties.
fn prefs_of(d: &Document) -> String {
    let p = Package::read(&d.save().unwrap()).unwrap();
    let part = p.rel_of_kind("", "custom-properties").unwrap().target;
    let xml = String::from_utf8(p.get(&part).unwrap().to_vec()).unwrap();
    let mut out = String::new();
    for n in 1.. {
        let Some((_, rest)) = xml.split_once(&format!("name=\"ZOTERO_PREF_{n}\"")) else { break };
        let text =
            unescape(rest.split_once("<vt:lpwstr").unwrap().1.split_once('>').unwrap().1.split_once("</").unwrap().0);
        assert!(text.chars().count() <= 255);
        out += &text;
    }
    out
}

fn style(id: &str, language: &str, notes: Option<NoteKind>) -> CiteStyle {
    CiteStyle { id: id.into(), language: language.into(), notes }
}

fn set_style(d: &mut Document, s: &CiteStyle) {
    d.edit(None, |e| e.set_cite_style(s).map(|()| None)).unwrap();
}

const ZOTERO: &str = "<data data-version=\"3\" zotero-version=\"8.0.5\"><session id=\"2aQefBbM\"/>\
    <style id=\"http://www.zotero.org/styles/chicago-notes-bibliography\" locale=\"nb-NO\" hasBibliography=\"1\" \
    bibliographyStyleHasBeenSet=\"0\"/><prefs><pref name=\"fieldType\" value=\"Field\"/>\
    <pref name=\"automaticJournalAbbreviations\" value=\"true\"/><pref name=\"noteType\" value=\"2\"/></prefs></data>";

#[test]
fn the_style_that_zotero_chose_is_read() {
    let mut files = files(&p(&t("Text")));
    with_prefs(&mut files, ZOTERO);
    let mut d = read(files);
    assert_eq!(d.snapshot().cite_style(), Some(style(CHICAGO, "nb-NO", Some(NoteKind::End))));

    // Another style leaves all else that Zotero keeps there.
    set_style(&mut d, &style(APA, "id-ID", None));
    let prefs = prefs_of(&d);
    for kept in ["id=\"2aQefBbM\"", "name=\"automaticJournalAbbreviations\" value=\"true\"", "zotero-version=\"8.0.5\""]
    {
        assert!(prefs.contains(kept), "{kept} in {prefs}");
    }
    assert!(prefs.contains(&format!("<style id=\"{APA}\" locale=\"id-ID\"")), "{prefs}");
    assert!(part(&d, "docProps/custom1.xml").contains(">History<"));
    let d = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(d.snapshot().cite_style(), Some(style(APA, "id-ID", None)));
}

#[test]
fn newer_settings_of_zotero_stay_in_their_form() {
    let prefs = json!({
        "style": {"styleID": APA, "locale": "en-GB", "hasBibliography": true, "bibliographyStyleHasBeenSet": true},
        "prefs": {"fieldType": "Field", "noteType": 0, "other": [1, 2]},
        "sessionID": "abc", "zoteroVersion": "9.0", "dataVersion": 4
    });
    let mut files = files(&p(&t("Text")));
    with_prefs(&mut files, &prefs.to_string());
    let mut d = read(files);
    assert_eq!(d.snapshot().cite_style(), Some(style(APA, "en-GB", None)));
    set_style(&mut d, &style(CHICAGO, "en-GB", Some(NoteKind::End)));
    let now: Value = serde_json::from_str(&prefs_of(&d)).unwrap();
    assert_eq!(now["style"]["styleID"], CHICAGO);
    assert_eq!(now["prefs"], json!({"fieldType": "Field", "noteType": 2, "other": [1, 2]}));
    assert_eq!((&now["sessionID"], &now["dataVersion"]), (&json!("abc"), &json!(4)));
}

#[test]
fn a_document_gets_a_style_and_undo_takes_it_away() {
    let mut d = open(&p(&t("Text")));
    assert_eq!(d.snapshot().cite_style(), None);
    let want = style(CHICAGO, "en-US", Some(NoteKind::Foot));
    set_style(&mut d, &want);
    let prefs = prefs_of(&d);
    assert!(prefs.starts_with("<data data-version=\"3\""), "{prefs}");
    assert!(prefs.contains("<pref name=\"fieldType\" value=\"Field\"/>"), "{prefs}");
    assert!(prefs.contains("<pref name=\"noteType\" value=\"1\"/>"), "{prefs}");
    let saved = Package::read(&d.save().unwrap()).unwrap();
    let types = String::from_utf8(saved.get("[Content_Types].xml").unwrap().to_vec()).unwrap();
    assert!(types.contains("custom-properties+xml"), "{types}");
    assert_eq!(read(saved).snapshot().cite_style(), Some(want.clone()));

    d.undo().unwrap();
    assert_eq!(d.snapshot().cite_style(), None);
    assert!(Package::read(&d.save().unwrap()).unwrap().rel_of_kind("", "custom-properties").is_none());
    d.redo().unwrap();
    assert_eq!(d.snapshot().cite_style(), Some(want));
}

fn book(title: &str) -> Map<String, Value> {
    let v = json!({"type": "book", "title": title, "author": [{"family": "Quote", "given": "A \"B\" <C> & D"}]});
    v.as_object().unwrap().clone()
}

#[test]
fn sources_are_kept_in_the_document() {
    let mut d = open(&p(&t("Text")));
    assert!(d.snapshot().sources().is_empty());
    let mut keys = Vec::new();
    d.edit(None, |e| {
        keys = ["First", "Second"].iter().map(|b| e.add_source(&book(b))).collect::<Result<Vec<_>, _>>()?;
        Ok(None)
    })
    .unwrap();
    assert_ne!(keys[0], keys[1]);
    let titles = |d: &Document| {
        let mut all: Vec<_> =
            d.snapshot().sources().iter().map(|s| s.data["title"].as_str().unwrap().to_string()).collect();
        all.sort();
        all
    };
    assert_eq!(titles(&d), ["First", "Second"]);
    d.edit(None, |e| e.change_source(&keys[0], &book("Changed")).map(|()| None)).unwrap();
    d.edit(None, |e| e.drop_source(&keys[1]).map(|()| None)).unwrap();

    let again = Document::open(&d.save().unwrap()).unwrap();
    let all = again.snapshot().sources();
    assert_eq!(all.len(), 1);
    assert_eq!((&all[0].key, all[0].cited), (&keys[0], 0));
    assert_eq!(all[0].data["author"], book("")["author"]);
    // Word keeps a part of its own for each program, and wants a description beside it.
    let saved = Package::read(&d.save().unwrap()).unwrap();
    let item = saved.rel_of_kind("word/document.xml", "customXml").unwrap().target;
    let about = saved.rel_of_kind(&item, "customXmlProps").unwrap().target;
    assert!(saved.get(&about).is_some());

    d.undo().unwrap();
    assert_eq!(titles(&d), ["Changed", "Second"]);
    d.undo().unwrap();
    d.undo().unwrap();
    assert!(d.snapshot().sources().is_empty());
    assert!(Package::read(&d.save().unwrap()).unwrap().rel_of_kind("word/document.xml", "customXml").is_none());
}

const IEEE: &str = "http://www.zotero.org/styles/ieee";

/// An article with a name and a year, as Zotero knows it.
fn article(name: &str, year: u32) -> Value {
    json!({
        "id": name, "type": "article-journal", "title": format!("About {name}"), "container-title": "Journal",
        "author": [{"family": name, "given": "Ada"}], "issued": {"date-parts": [[year]]}
    })
}

fn address(name: &str) -> String {
    format!("http://zotero.org/users/1/items/{name}")
}

/// The code of a citation of articles, which says that it shows a text.
fn code(names: &[&str], shown: &str) -> Value {
    let item = |n: &&str| json!({"id": 7, "uris": [address(n)], "itemData": article(n, 2000 + n.len() as u32)});
    json!({
        "citationID": "abc", "properties": {"formattedCitation": shown, "plainCitation": shown, "noteIndex": 0},
        "citationItems": names.iter().map(item).collect::<Vec<_>>(), "schema": "s"
    })
}

fn cite_with(code: &Value, shown: &str) -> String {
    field(
        &format!("ADDIN ZOTERO_ITEM CSL_CITATION {}", code.to_string().replace('&', "&amp;").replace('<', "&lt;")),
        shown,
    )
}

fn cite(names: &[&str], shown: &str) -> String {
    cite_with(&code(names, shown), shown)
}

const LIST: &str = "ADDIN ZOTERO_BIBL {\"uncited\":[],\"omitted\":[],\"custom\":[]} CSL_BIBLIOGRAPHY";

/// A document whose citations are written in a style.
fn cited_in(id: &str, body: &str) -> Document {
    let mut files = files(body);
    let notes = if id == CHICAGO { 1 } else { 0 };
    let prefs = format!(
        "<data data-version=\"3\" zotero-version=\"7\"><session id=\"a\"/><style id=\"{id}\" locale=\"en-US\"/>\
         <prefs><pref name=\"fieldType\" value=\"Field\"/><pref name=\"noteType\" value=\"{notes}\"/></prefs></data>"
    );
    with_prefs(&mut files, &prefs);
    read(files)
}

#[test]
fn citations_are_read_with_what_they_cite() {
    let mut with_page = code(&["Lee", "Poe"], "x");
    with_page["citationItems"][1]["locator"] = json!("12");
    with_page["citationItems"][1]["label"] = json!("page");
    with_page["citationItems"][1]["prefix"] = json!("see ");
    with_page["citationItems"][0]["suppress-author"] = json!(true);
    with_page["properties"]["unsorted"] = json!(true);
    let mut old = code(&["Poe"], "y");
    // Older versions have one address, and it can be another one of the same source.
    old["citationItems"][0]["uri"] = json!([address("Poe"), "other"]);
    old["citationItems"][0].as_object_mut().unwrap().remove("uris");
    let body = p(&(t("A ") + &cite_with(&with_page, "x"))) + &p(&(cite_with(&old, "y") + &cite(&["Lee"], "changed")));
    let d = cited_in(APA, &body);
    let all = d.snapshot().citations();
    let page = Cite {
        locator: Some("12".into()),
        label: Some("page".into()),
        prefix: "see ".into(),
        ..Cite::of(&address("Poe"))
    };
    let first = Citation {
        cites: vec![Cite { suppress_author: true, ..Cite::of(&address("Lee")) }, page],
        unsorted: true,
        note: 0,
    };
    assert_eq!(all[0].citation, first);
    assert_eq!(all[1].citation.cites, [Cite::of(&address("Poe"))]);
    assert_eq!(all.len(), 3);
    let sources: Vec<_> =
        d.snapshot().sources().into_iter().map(|s| (s.key, s.cited, s.data["title"].clone())).collect();
    assert_eq!(sources, [(address("Lee"), 2, json!("About Lee")), (address("Poe"), 2, json!("About Poe"))]);
}

/// Entries of a list as Zotero writes them: a paragraph each, and the end in the one after.
fn list_of(entries: &[&str]) -> String {
    let whole = field(&LIST.replace('"', "&quot;"), "|");
    let (begin, end) = whole.split_once(&t("|")).unwrap();
    let tabbed = |e: &&str| e.split('\t').map(t).collect::<Vec<_>>().join("<w:r><w:tab/></w:r>");
    let mut all: Vec<String> = entries.iter().map(tabbed).collect();
    all[0].insert_str(0, begin);
    all.iter().map(|e| styled("Bibliography", e)).collect::<String>() + &p(end)
}

/// The codes of all citations as they would be saved.
fn codes(d: &Document) -> Vec<Value> {
    let code = |c: &write_doc::InText| {
        let code = &c.field.code;
        serde_json::from_str(&code[code.find('{').unwrap()..=code.rfind('}').unwrap()]).unwrap()
    };
    d.snapshot().citations().iter().map(code).collect()
}

const LEE: &str = "[1]\tA. Lee, “About Lee,” Journal, 2003.";
const POE: &str = "[2]\tA. Poe, “About Poe,” Journal, 2003.";

#[test]
fn citations_and_their_list_follow_a_change() {
    let body = [
        p(&(t("One ") + &cite(&["Lee"], "[1]"))),
        p(&(t("Two ") + &cite(&["Poe"], "[2]"))),
        p(&(t("Three ") + &cite(&["Lee", "Poe"], "[1], [2]"))),
        list_of(&[LEE, POE]),
        p(&t("End")),
    ];
    let mut d = cited_in(IEEE, &body.concat());
    let was = text(&d);
    // What is about something else leaves them alone.
    insert(&mut d, 0, 0, "x");
    assert_eq!(freshen(&mut d), []);
    d.undo().unwrap();
    remove(&mut d, 0);
    freshen(&mut d);
    let now = format!("Two [1]|Three [1], [2]|{}|{}||End", POE.replace("[2]", "[1]"), LEE.replace("[1]", "[2]"));
    assert_eq!(text(&d), now);
    assert_eq!(codes(&d)[0]["properties"]["plainCitation"], "[1]");
    assert_eq!(codes(&d)[1]["properties"]["formattedCitation"], "[1], [2]");
    assert_eq!(codes(&d)[1]["citationID"], "abc");
    // A name in italics is one that the style asks for.
    let snap = d.snapshot().clone();
    let entry = snap.body().paras()[2].clone();
    let slanted = |r: &&write_doc::model::Run| r.props.has("i");
    assert_eq!(entry.runs.iter().filter(slanted).map(|r| r.len).sum::<usize>(), "Journal".len());
    d.undo().unwrap();
    assert_eq!(text(&d), was);
    d.redo().unwrap();
    assert_eq!(text(&d), now);
}

#[test]
fn only_what_a_change_is_about_is_written_anew() {
    // Another version of the style has written these, and the last one was changed by hand.
    let own = cite_with(&code(&["Hall"], "[4]"), "[4, my note]");
    let body =
        [p(&(t("One ") + &cite(&["Lee"], "[1.]"))), p(&cite(&["Poe"], "[2.]")), p(&cite(&["Zoe"], "[3.]")), p(&own)];
    let mut d = cited_in(IEEE, &body.concat());
    remove(&mut d, 1);
    freshen(&mut d);
    assert_eq!(text(&d), "One [1.]|[2]|[4, my note]");
}

#[test]
fn notes_shorten_what_was_cited_before() {
    let refer = |n: u32| format!("<w:r><w:footnoteReference w:id=\"{n}\"/></w:r>");
    let note = |n: u32, shown: &str| format!("<w:footnote w:id=\"{n}\">{}</w:footnote>", p(&cite(&["Lee"], shown)));
    let mut files = files(&(p(&(t("A") + &refer(1))) + &p(&(t("B") + &refer(2)))));
    let long = "Ada Lee, “About Lee,” Journal, 2003.";
    let notes = note(1, long) + &note(2, "Lee, “About Lee.”");
    add(&mut files, "footnotes", format!("<w:footnotes{}>{notes}</w:footnotes>", ns()));
    with_prefs(&mut files, &ZOTERO.replace("nb-NO", "en-US"));
    let mut d = read(files);
    assert_eq!(d.snapshot().citations().iter().map(|c| c.citation.note).collect::<Vec<_>>(), [1, 2]);
    remove(&mut d, 0);
    freshen(&mut d);
    let shown = |d: &Document| {
        let c = &d.snapshot().citations()[0];
        d.snapshot().para(c.field.result.start.para).unwrap().plain()
    };
    assert_eq!(shown(&d), long);
    assert_eq!(codes(&d)[0]["properties"]["noteIndex"], 1);
    assert_eq!(
        codes(&d)[0]["properties"]["formattedCitation"],
        long.replace("Journal", "{\\i{}Journal}").replace('“', "\\uc0\\u8220{}").replace('”', "\\uc0\\u8221{}")
    );
}
