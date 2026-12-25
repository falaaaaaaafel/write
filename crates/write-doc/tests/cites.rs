//! Citations in a document, in the form that Zotero gives them.
mod util;
use serde_json::{Map, Value, json};
use util::*;
use write_cite::{Citation, Cite};
use write_doc::{CiteStyle, Document, Listed, NoteKind, Pos, StyleSample, package::Package};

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
    d.edit(None, |e| e.change_source(&keys[0], &book("Changed"), &mut Vec::new()).map(|()| None)).unwrap();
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
    cited_with(id, files(body))
}

/// The same with footnotes.
fn noted_in(id: &str, body: &str, notes: &[&str]) -> Document {
    let mut files = files(body);
    let note = |(n, text): (usize, &&str)| format!("<w:footnote w:id=\"{}\">{text}</w:footnote>", n + 1);
    let notes: String = notes.iter().enumerate().map(note).collect();
    add(&mut files, "footnotes", format!("<w:footnotes{}>{notes}</w:footnotes>", ns()));
    cited_with(id, files)
}

fn cited_with(id: &str, mut files: Package) -> Document {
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

fn sources(d: &mut Document, names: &[(&str, u32)]) -> Vec<String> {
    let mut keys = Vec::new();
    let add = |e: &mut write_doc::Editor| {
        for (name, year) in names {
            keys.push(e.add_source(article(name, *year).as_object().unwrap())?);
        }
        Ok(None)
    };
    d.edit(None, add).unwrap();
    keys
}

fn restyle(d: &mut Document, id: &str, notes: Option<NoteKind>) {
    let style = style(id, "en-US", notes);
    d.edit(None, |e| e.change_cite_style(&style, &mut Vec::new()).map(|()| None)).unwrap();
    freshen(d);
}

fn put(d: &mut Document, n: usize, place: usize, cites: &[Cite]) {
    let at = at(d, n, place);
    d.edit(None, |e| e.insert_citation(at, cites).map(|_| None)).unwrap();
    freshen(d);
}

fn put_list(d: &mut Document, n: usize, title: Option<&str>) {
    let at = at(d, n, 0);
    d.edit(None, |e| e.insert_source_list(at, title, &mut Vec::new()).map(|()| None)).unwrap();
    freshen(d);
}

/// The text itself, without its notes.
fn main_text(d: &Document) -> String {
    d.snapshot().body().paras().iter().map(|p| p.plain()).collect::<Vec<_>>().join("|")
}

/// The text of every note, in the order of the alphabet.
fn in_notes(d: &Document) -> Vec<String> {
    let notes = d.snapshot().stories.iter().filter(|s| s.part.contains("notes"));
    let real =
        |b: &&write_doc::model::Block| b.find_para(&mut |p| (!p.plain().trim().is_empty()).then_some(())).is_some();
    let text = |b: &write_doc::model::Block| {
        let mut out = Vec::new();
        b.each_para(&mut |p| out.push(p.plain()));
        out.join("|")
    };
    let mut all: Vec<_> = notes.flat_map(|s| s.blocks.iter().filter(real).map(text).collect::<Vec<_>>()).collect();
    all.sort();
    all
}

#[test]
fn sources_are_cited_and_listed() {
    let mut d = open(&[p(&t("Birds fly .")), p(&t("They sing .")), p(""), p(&t("End"))].concat());
    let keys = sources(&mut d, &[("Poe", 1845), ("Lee", 1960)]);
    restyle(&mut d, APA, None);
    put(&mut d, 0, 10, &[Cite::of(&keys[0])]);
    let page = Cite { locator: Some("12".into()), label: Some("page".into()), ..Cite::of(&keys[1]) };
    put(&mut d, 1, 10, &[page, Cite { suffix: " and others".into(), ..Cite::of(&keys[0]) }]);
    put_list(&mut d, 2, Some("References"));
    let list = "Lee, A. (1960). About Lee. Journal.|Poe, A. (1845). About Poe. Journal.";
    let whole = "Birds fly (Poe, 1845).|They sing (Lee, 1960, p. 12; Poe, 1845 and others).|References|LIST||End";
    assert_eq!(text(&d), whole.replace("LIST", list));
    // It is what Zotero writes and reads.
    let code = &codes(&d)[1];
    let item = &code["citationItems"][0];
    assert_eq!((&item["uris"], &item["locator"], &item["label"]), (&json!([keys[1]]), &json!("12"), &json!("page")));
    assert_eq!((&item["itemData"]["title"], &item["itemData"]["id"]), (&json!("About Lee"), &json!(keys[1])));
    assert_eq!(code["citationID"].as_str().unwrap().len(), 8);
    assert_eq!(code["schema"], "https://github.com/citation-style-language/schema/raw/master/csl-citation.json");
    let xml = part(&d, "word/document.xml");
    assert!(
        xml.contains("ADDIN ZOTERO_BIBL {&quot;uncited&quot;:[],")
            || xml.contains("ADDIN ZOTERO_BIBL {\"uncited\":[],")
    );
    assert_eq!(xml.matches("<w:pStyle w:val=\"Bibliography\"/>").count(), 2);
    assert!(part(&d, "word/styles.xml").contains("w:hanging=\"720\""));
    // The same after it was saved and opened.
    let d = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(d.snapshot().sources().iter().map(|s| s.cited).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(text(&d), whole.replace("LIST", list));
}

#[test]
fn citations_can_be_changed() {
    let body = p(&(t("One ") + &cite(&["Lee"], "(Lee, 2003)") + &t(" two ") + &cite(&["Poe"], "(Poe, 2003)")));
    let mut d = cited_in(APA, &body);
    let change = |d: &mut Document, n: usize, cites: &[Cite]| {
        let c = d.snapshot().citations()[n].clone();
        d.edit(None, |e| e.change_citation(&c, cites, &mut Vec::new()).map(|()| None)).unwrap();
        freshen(d);
    };
    let (lee, poe) = (Cite::of(&address("Lee")), Cite::of(&address("Poe")));
    change(&mut d, 0, &[Cite { suppress_author: true, ..lee.clone() }, poe.clone()]);
    assert_eq!(text(&d), "One (2003; Poe, 2003) two (Poe, 2003)");
    // What Zotero knows a source by stays with it.
    assert_eq!(codes(&d)[0]["citationItems"][1]["uris"], json!([address("Poe")]));
    assert_eq!(codes(&d)[0]["citationItems"][1]["id"], 7);
    change(&mut d, 0, &[lee]);
    assert_eq!(codes(&d)[0]["citationItems"][0].get("suppress-author"), None);
    // One that cites nothing goes, with the blank before it.
    change(&mut d, 0, &[]);
    assert_eq!(text(&d), "One two (Poe, 2003)");
}

#[test]
fn a_citation_can_have_a_text_of_its_own() {
    // Zotero tells so when it was asked to keep what somebody typed.
    let mut kept = code(&["Lee"], "(Lee, 2003)");
    kept["properties"]["dontUpdate"] = json!(true);
    let mut d = cited_in(APA, &(p(&cite_with(&kept, "Lee says")) + &p(&cite(&["Poe"], "(Poe, 2003)"))));
    d.edit(None, |e| e.renew_citations().map(|_| None)).unwrap();
    assert_eq!(text(&d), "Lee says|(Poe, 2003)");
    let props = codes(&d)[0]["properties"].clone();
    assert_eq!((&props["dontUpdate"], &props["plainCitation"]), (&json!(true), &json!("(Lee, 2003)")));
    // Changed on purpose, it says again what the style wants.
    let c = d.snapshot().citations()[0].clone();
    d.edit(None, |e| e.change_citation(&c, &[Cite::of(&address("Lee"))], &mut Vec::new()).map(|()| None)).unwrap();
    freshen(&mut d);
    assert_eq!(text(&d), "(Lee, 2003)|(Poe, 2003)");
    assert_eq!(codes(&d)[0]["properties"].get("dontUpdate"), None);
}

#[test]
fn another_style_moves_citations_into_notes_and_back() {
    let body = [
        p(&(t("One ") + &cite(&["Lee"], "(Lee, 2003)") + &t(". Two ") + &cite(&["Poe"], "(Poe, 2003)") + &t(" and."))),
        list_of(&["Lee, A. (2003). About Lee. Journal.", "Poe, A. (2003). About Poe. Journal."]),
    ];
    let mut d = cited_in(APA, &body.concat());
    let was = main_text(&d);
    restyle(&mut d, CHICAGO, Some(NoteKind::Foot));
    let entry = |name: &str| format!("{name}, Ada. “About {name}.” Journal, 2003.");
    assert_eq!(main_text(&d), format!("One. Two and.|{}|{}|", entry("Lee"), entry("Poe")));
    assert_eq!(in_notes(&d), [" Ada Lee, “About Lee,” Journal, 2003.", " Ada Poe, “About Poe,” Journal, 2003."]);
    // The mark stands after the full stop.
    let first = d.snapshot().body().paras()[0].clone();
    assert_eq!(first.note_marks().iter().map(|m| first.plain_in(0..m.start)).collect::<Vec<_>>(), ["One.", "One. Two"]);
    assert_eq!(codes(&d)[1]["properties"]["noteIndex"], 2);
    restyle(&mut d, CHICAGO, Some(NoteKind::End));
    assert_eq!(d.snapshot().all_notes().into_keys().map(|n| n.kind).collect::<Vec<_>>(), [NoteKind::End; 2]);
    restyle(&mut d, APA, None);
    assert_eq!(main_text(&d), was);
    assert_eq!(in_notes(&d), [""; 0]);
    for _ in 0..3 {
        d.undo().unwrap();
    }
    assert_eq!(main_text(&d), was);
}

#[test]
fn what_is_known_about_a_source_changes_everywhere() {
    let mut d =
        cited_in(APA, &(p(&cite(&["Lee"], "(Lee, 2003)")) + &p(&cite(&["Lee", "Poe"], "(Lee, 2003; Poe, 2003)"))));
    let mut source = d.snapshot().sources()[0].clone();
    source.data["issued"] = json!({"date-parts": [[1999]]});
    d.edit(None, |e| e.change_source(&source.key, &source.data, &mut Vec::new()).map(|()| None)).unwrap();
    freshen(&mut d);
    assert_eq!(text(&d), "(Lee, 1999)|(Lee, 1999; Poe, 2003)");
    assert_eq!(codes(&d)[1]["citationItems"][0]["itemData"]["id"], "Lee");
}

/// What the style for entries says about its paragraphs.
fn entry_style(d: &mut Document) -> String {
    let xml = part(d, "word/styles.xml");
    let (_, after) = xml.split_once("w:styleId=\"Bibliography\"").unwrap();
    let style = after.split_once("</w:style>").unwrap().0;
    style.split_once("<w:pPr>").unwrap().1.split_once("</w:pPr>").unwrap().0.to_string()
}

#[test]
fn the_list_stands_as_its_style_wants() {
    let mut d = cited_in(APA, &(p(&cite(&["Lee", "Poe"], "(Lee, 2003; Poe, 2003)")) + &p("") + &p(&t("End"))));
    put_list(&mut d, 1, None);
    let hanging =
        "<w:spacing w:after=\"0\" w:line=\"480\" w:lineRule=\"auto\"/><w:ind w:left=\"720\" w:hanging=\"720\"/>";
    assert_eq!(entry_style(&mut d), hanging);
    restyle(&mut d, IEEE, None);
    let numbered = "<w:tabs><w:tab w:val=\"left\" w:pos=\"384\"/></w:tabs>\
                    <w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/><w:ind w:left=\"384\" w:hanging=\"384\"/>";
    assert_eq!(entry_style(&mut d), numbered);
    // The paragraphs of the entries are those of before, with whatever they were given.
    let first = d.snapshot().body().paras()[1].clone();
    d.edit(None, |e| e.set_props(first.id, &first.props.with("keepLines", Some("<w:keepLines/>"))).map(|()| None))
        .unwrap();
    put(&mut d, 0, 0, &[Cite::of(&address("Poe"))]);
    assert_eq!(entry_style(&mut d), numbered);
    let list: Vec<_> = d.snapshot().body().paras()[1..3].to_vec();
    assert_eq!(
        list.iter().map(|p| p.plain()).collect::<Vec<_>>(),
        [POE.replace("[2]", "[1]"), LEE.replace("[1]", "[2]")]
    );
    assert!(list.iter().all(|p| p.props.has("keepLines")));
}

const OWN: &str = r#"<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0"><info><title>Mine</title>
<id>http://example.org/mine</id><updated>2020-01-01T00:00:00Z</updated></info>
<citation><layout prefix="&lt;" suffix=">" delimiter="; "><text variable="title"/></layout></citation></style>"#;

#[test]
fn a_document_can_bring_its_own_style() {
    let mut d = cited_in("http://example.org/mine", &p(&cite(&["Lee"], "(Lee, 2003)")));
    d.edit(None, |e| e.renew_citations().map(|_| None)).unwrap();
    // As long as it is not known, all stays as it is.
    assert_eq!(text(&d), "(Lee, 2003)");
    assert!(!d.snapshot().knows_cite_style());
    assert!(d.edit(None, |e| e.add_cite_style("<style/>").map(|_| None)).is_err());
    d.edit(None, |e| e.add_cite_style(OWN).map(|_| None)).unwrap();
    let mut d = Document::open(&d.save().unwrap()).unwrap();
    assert!(d.snapshot().knows_cite_style());
    assert_eq!(d.snapshot().own_cite_styles().iter().map(|a| &*a.title).collect::<Vec<_>>(), ["Mine"]);
    d.edit(None, |e| e.renew_citations().map(|_| None)).unwrap();
    assert_eq!(text(&d), "<About Lee>");
    assert_eq!(d.snapshot().sources().len(), 1);
}

#[test]
fn what_a_citation_says_is_not_for_typing() {
    let own = cite_with(&code(&["Hall"], "(Hall, 2004)"), "as Hall says");
    let body = p(&cite(&["Lee"], "(Lee, 2003)")) + &p(&own) + &list_of(&["Lee, A. (2003). About Lee. Journal."]);
    // Behind so many letters that show.
    let inside = |d: &Document, n: usize, seen: usize| {
        let p = d.snapshot().body().paras()[n].clone();
        Pos { para: p.id, at: p.seen_in(0..p.len())[seen].0 }
    };
    let kept = |d: &Document, n: usize, seen: usize| {
        let formats = write_doc::format::Formats::new(d.snapshot());
        d.snapshot().kept_at(&formats, inside(d, n, seen)).is_some()
    };
    let d = cited_in(APA, &body);
    assert_eq!([kept(&d, 0, 6), kept(&d, 1, 6), kept(&d, 2, 6)], [true, false, true]);
    let d = cited_in("http://example.org/mine", &body);
    assert_eq!([kept(&d, 0, 6), kept(&d, 1, 6), kept(&d, 2, 6)], [false; 3]);
}

#[test]
fn a_source_can_be_listed_always_or_never() {
    let list = list_of(&["Lee, A. (2003). About Lee. Journal.", "Poe, A. (2003). About Poe. Journal."]);
    let mut d = cited_in(APA, &(p(&cite(&["Lee", "Poe"], "(Lee, 2003; Poe, 2003)")) + &list));
    let keys = sources(&mut d, &[("Hall", 1990)]);
    let set = |d: &mut Document, key: &str, listed: Listed| {
        d.edit(None, |e| e.list_source(key, listed, &mut Vec::new()).map(|()| None)).unwrap();
        freshen(d);
    };
    set(&mut d, &keys[0], Listed::Always);
    set(&mut d, &address("Lee"), Listed::Never);
    assert_eq!(
        text(&d).split_once('|').unwrap().1,
        "Hall, A. (1990). About Hall. Journal.|Poe, A. (2003). About Poe. Journal.|"
    );
    assert_eq!(d.snapshot().listed(&keys[0]), Some(Listed::Always));
    assert_eq!(d.snapshot().listed(&address("Poe")), Some(Listed::Cited));
    set(&mut d, &keys[0], Listed::Never);
    set(&mut d, &address("Lee"), Listed::Cited);
    assert_eq!(
        text(&d).split_once('|').unwrap().1,
        "Lee, A. (2003). About Lee. Journal.|Poe, A. (2003). About Poe. Journal.|"
    );
    let xml = part(&d, "word/document.xml").replace("&quot;", "\"");
    let json = xml.split_once("ZOTERO_BIBL ").unwrap().1.split_once(" CSL").unwrap().0.to_string();
    assert_eq!(json, format!("{{\"uncited\":[],\"omitted\":[[\"{}\"]],\"custom\":[]}}", keys[0]));
    assert_eq!(open(&p("")).snapshot().listed("x"), None);
}

#[test]
fn one_can_see_beforehand_what_a_citation_says() {
    let mut d = cited_in(IEEE, &(p(&t("A")) + &p(&cite(&["Lee"], "[1]"))));
    let keys = sources(&mut d, &[("Hall", 1990)]);
    let plain = |runs: Option<Vec<write_cite::Run>>| runs.unwrap().iter().map(|r| r.text.as_str()).collect::<String>();
    let ieee = d.snapshot().cite_style().unwrap();
    let page = Cite { locator: Some("5".into()), ..Cite::of(&keys[0]) };
    // It has the number that it would get there.
    let (first, own) = (at(&d, 0, 1), at(&d, 1, 0));
    assert_eq!(plain(d.preview_citation(&ieee, first, &[Cite::of(&address("Lee")), page.clone()])), "[1], [2, p. 5]");
    assert_eq!(plain(d.preview_citation(&ieee, first, std::slice::from_ref(&page))), "[1, p. 5]");
    assert_eq!(plain(d.preview_citation(&ieee, own, &[Cite::of(&address("Lee")), page.clone()])), "[1], [2, p. 5]");
    // Another style can be tried without a change.
    let apa = CiteStyle { id: APA.into(), ..ieee.clone() };
    let data = article("Poe", 1845).as_object().unwrap().clone();
    assert_eq!(plain(d.preview_entry(&apa, &data)), "Poe, A. (1845). About Poe. Journal.");
    assert_eq!(plain(d.preview_citation(&apa, first, std::slice::from_ref(&page))), "(Hall, 1990, p. 5)");
    let unknown = CiteStyle { id: "http://x.org/none".into(), ..ieee.clone() };
    assert_eq!(d.preview_entry(&unknown, &data), None);
    assert_eq!(d.snapshot().cite_style(), Some(ieee.clone()));
    let both = [data, article("Lee", 2003).as_object().unwrap().clone()];
    let sample = StyleSample::of(&ieee, None, &both).unwrap();
    assert_eq!(plain(Some(sample.citation)), "[1], [2]");
    assert_eq!(plain(sample.entries.last().cloned()), "[2]\tA. Lee, “About Lee,” Journal, 2003.");
    assert_eq!(StyleSample::of(&unknown, None, &both), None);
}

#[test]
fn a_damaged_style_of_a_document_leaves_what_the_citations_say() {
    let mut d = cited_in("http://example.org/mine", &(p(&cite(&["Lee"], "(Lee, 2003)")) + &p(&t("A"))));
    d.edit(None, |e| e.add_cite_style(OWN).map(|_| None)).unwrap();
    let mut package = Package::read(&d.save().unwrap()).unwrap();
    let read = |name: &str| String::from_utf8_lossy(package.get(name).unwrap()).into_owned();
    let has_it = |name: &&str| read(name).contains("&lt;layout");
    let name = package.names().find(has_it).unwrap().to_string();
    let damaged = read(&name).replace("&lt;layout", "&lt;layout prefix=x");
    package.set(&name, damaged.into_bytes());
    let mut d = Document::open(&package.write().unwrap()).unwrap();
    assert!(!d.snapshot().knows_cite_style());
    assert!(d.snapshot().own_cite_styles().is_empty());
    d.edit(None, |e| e.renew_citations().map(|_| None)).unwrap();
    assert_eq!(text(&d), "(Lee, 2003)|A");
}

/// All parts of the document that hold text, as they would be saved.
fn all_xml(d: &Document) -> String {
    let saved = Package::read(&d.save().unwrap()).unwrap();
    let parts = saved.names().filter(|n| n.contains("note") || n.contains("document.xml"));
    parts.map(|n| String::from_utf8(saved.get(n).unwrap().to_vec()).unwrap()).collect()
}

const IN_NOTE: &str = "Ada Lee, “About Lee,” Journal, 2003.";
const PICTURE: &str = "<w:r><w:pict><x/></w:pict></w:r>";
const SIGN: &str = "<w:r><w:sym w:font=\"Symbol\" w:char=\"F061\"/></w:r>";

#[test]
fn a_note_that_says_more_than_its_citation_stays() {
    let struck = "<w:del w:id=\"5\" w:author=\"A\"><w:r><w:delText>struck</w:delText></w:r></w:del>";
    let kept = [
        (t("mine"), "mine"),
        (PICTURE.into(), "w:pict"),
        (SIGN.into(), "F061"),
        ("<w:r><w:commentReference w:id=\"3\"/></w:r>".into(), "commentReference"),
        ("<w:bookmarkStart w:id=\"1\" w:name=\"here\"/><w:bookmarkEnd w:id=\"1\"/>".into(), "here"),
        (struck.into(), "struck"),
        (format!("</w:p><w:p>{PICTURE}"), "w:pict"),
        (format!("</w:p><w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl><w:p>", p("")), "w:tbl"),
        // A tab and a full stop say nothing on their own.
        ("<w:r><w:tab/></w:r>".to_string() + &t(". "), ""),
    ];
    let mark = t("A") + "<w:r><w:footnoteReference w:id=\"1\"/></w:r>" + &t(" b.");
    for (more, sign) in kept {
        let note = p(&("<w:r><w:footnoteRef/></w:r>".to_string() + &t(" ") + &cite(&["Lee"], IN_NOTE) + &more));
        let mut d = noted_in(CHICAGO, &p(&mark), &[&note]);
        restyle(&mut d, APA, None);
        if sign.is_empty() {
            assert_eq!((main_text(&d).as_str(), in_notes(&d).len()), ("A (Lee, 2003) b.", 0));
        } else {
            assert!(all_xml(&d).contains(sign), "{sign}");
            assert!(main_text(&d).starts_with("A") && !main_text(&d).contains("Lee"), "{sign}");
        }
    }
}

#[test]
fn a_text_of_ones_own_moves_with_all_that_is_in_it() {
    let slanted = "<w:r><w:rPr><w:i/><w:sz w:val=\"40\"/></w:rPr><w:t>The Raven</w:t></w:r>";
    let own = t("see ") + slanted + SIGN;
    let one = |shown: &str| cite_with(&code(&["Lee"], "(Lee, 2003)"), "|").replace(&t("|"), shown);
    let mut d = cited_in(APA, &(p(&(t("One ") + &one(&own) + &t(" end."))) + &p(&t("End"))));
    restyle(&mut d, CHICAGO, Some(NoteKind::Foot));
    assert_eq!((main_text(&d).as_str(), in_notes(&d)), ("One end.|End", vec![" see The Raven".to_string()]));
    let xml = all_xml(&d);
    // It looks like the note around it but for what makes it stand out.
    assert!(xml.contains("<w:rPr><w:i/></w:rPr><w:t>The Raven</w:t>"), "{xml}");
    assert!(xml.contains("F061"), "{xml}");
    restyle(&mut d, APA, None);
    assert_eq!((main_text(&d).as_str(), in_notes(&d).len()), ("One see The Raven end.|End", 0));
    let xml = all_xml(&d);
    assert!(xml.contains("<w:rPr><w:i/></w:rPr>") && xml.contains("F061"), "{xml}");
    // What belongs to the part of the file that it is in stays there with the citation.
    let own = t("see ")
        + "<w:r><w:pict xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><x r:id=\"rId1\"/></w:pict></w:r>";
    let mut d = cited_in(APA, &(p(&(t("One ") + &one(&own) + &t(" end."))) + &p(&t("End"))));
    restyle(&mut d, CHICAGO, Some(NoteKind::Foot));
    assert_eq!((main_text(&d).as_str(), in_notes(&d).len()), ("One see  end.|End", 0));
    assert!(all_xml(&d).contains("rId1"));
}

#[test]
fn a_list_in_another_order_loses_the_right_entry() {
    let entry = |name: &str| format!("{name}, A. (2003). About {name}. Journal.");
    let rows = ["Lee", "Poe", "Ash"].map(entry);
    let body = p(&cite(&["Lee"], "(Lee, 2003)"))
        + &p(&cite(&["Poe"], "(Poe, 2003)"))
        + &p(&cite(&["Ash"], "(Ash, 2003)"))
        + &list_of(&rows.each_ref().map(String::as_str))
        + &p(&t("End"));
    // What says the same in another order than here is left alone.
    let mut d = cited_in(APA, &body);
    put(&mut d, 7, 0, &[Cite::of(&address("Lee"))]);
    assert!(main_text(&d).contains(&rows.join("|")), "{}", main_text(&d));
    let mut d = cited_in(APA, &body);
    remove(&mut d, 0);
    freshen(&mut d);
    let left = main_text(&d);
    assert!(left.contains(&rows[1]) && left.contains(&rows[2]) && !left.contains(&rows[0]), "{left}");
    // The same where numbers stand in the margin.
    let rows = [LEE, POE, "[3]\tA. Ash, “About Ash,” Journal, 2003."];
    let body = p(&cite(&["Lee"], "[1]")) + &p(&cite(&["Poe"], "[2]")) + &p(&cite(&["Ash"], "[3]")) + &list_of(&rows);
    let mut d = cited_in(IEEE, &body);
    remove(&mut d, 1);
    freshen(&mut d);
    let left = "[1]|[2]|[1]\tA. Lee, “About Lee,” Journal, 2003.|[2]\tA. Ash, “About Ash,” Journal, 2003.|";
    assert_eq!(main_text(&d), left);
}

/// Something with text in a box, for new programs and once more for old ones.
fn boxed(content: &str) -> String {
    let content = format!("<w:txbxContent>{content}</w:txbxContent>");
    let ns = "xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"";
    format!(
        "<w:r><mc:AlternateContent {ns}><mc:Choice Requires=\"wps\"><w:drawing>{content}</w:drawing></mc:Choice>\
         <mc:Fallback><w:pict>{content}</w:pict></mc:Fallback></mc:AlternateContent></w:r>"
    )
}

#[test]
fn citations_in_boxes_count_too() {
    let in_box = boxed(&p(&(t("See ") + &cite(&["Poe"], "[2]") + &t("."))));
    let body = p(&cite(&["Lee"], "[1]"))
        + &p(&(t("Box") + &in_box))
        + &p(&cite(&["Ash"], "[3]"))
        + &list_of(&[LEE, POE, "[3]\tA. Ash, “About Ash,” Journal, 2003."]);
    let mut d = cited_in(IEEE, &body);
    assert_eq!(d.snapshot().sources().len(), 3);
    remove(&mut d, 0);
    freshen(&mut d);
    assert_eq!(
        main_text(&d),
        "Box|[2]|[1]\tA. Poe, “About Poe,” Journal, 2003.|[2]\tA. Ash, “About Ash,” Journal, 2003.|"
    );
    let xml = part(&d, "word/document.xml");
    // Both copies say so and the list, the code as well.
    assert_eq!(xml.matches("<w:t>[1]</w:t>").count(), 3, "{xml}");
    assert_eq!(xml.matches("\"plainCitation\":\"[1]\"").count(), 2, "{xml}");
    let mut other = Document::open(&d.save().unwrap()).unwrap();
    assert_eq!(other.snapshot().citations().len(), 2);
    // A style with notes leaves it where it is, as a box has none.
    restyle(&mut other, CHICAGO, Some(NoteKind::Foot));
    assert_eq!(in_notes(&other), [" Ada Ash, “About Ash,” Journal, 2003."]);
    assert!(part(&other, "word/document.xml").contains("About Poe,” "));
    // What is known about a source changes there too.
    let mut data = article("Poe", 1845);
    data["title"] = json!("Of Ravens");
    d.edit(None, |e| e.change_source(&address("Poe"), data.as_object().unwrap(), &mut Vec::new()).map(|()| None))
        .unwrap();
    freshen(&mut d);
    assert_eq!(part(&d, "word/document.xml").matches("\"title\":\"Of Ravens\"").count(), 2);
    // Without the box it is gone from the list.
    remove(&mut d, 0);
    freshen(&mut d);
    assert_eq!(main_text(&d), "[1]|[1]\tA. Ash, “About Ash,” Journal, 2003.|");
}

/// A citation that tells nothing about its source, as Zotero writes it when it is not to keep that in documents.
fn cite_bare(name: &str, shown: &str) -> String {
    let mut code = code(&[name], shown);
    code["citationItems"][0].as_object_mut().unwrap().remove("itemData");
    cite_with(&code, shown)
}

#[test]
fn a_source_that_nothing_is_known_about_keeps_its_entry() {
    let ash = "[3]\tA. Ash, “About Ash,” Journal, 2003.";
    let body = p(&cite(&["Lee"], "[1]"))
        + &p(&cite_bare("Poe", "[2]"))
        + &p(&cite(&["Ash"], "[3]"))
        + &list_of(&[LEE, POE, ash])
        + &p(&t("End"));
    let mut d = cited_in(IEEE, &body);
    // A new one comes after it.
    let keys = sources(&mut d, &[("Kay", 1999)]);
    put(&mut d, 7, 0, &[Cite::of(&keys[0])]);
    assert_eq!(
        main_text(&d),
        format!("[1]|[2]|[3]|{LEE}|{POE}|{ash}|[4]\tA. Kay, “About Kay,” Journal, 1999.||[4]End")
    );
    // Its number is known all the same, and the rest of its entry stays.
    remove(&mut d, 0);
    freshen(&mut d);
    let left = "[1]|[2]|[1]\tA. Poe, “About Poe,” Journal, 2003.|[2]\tA. Ash, “About Ash,” Journal, 2003.|\
                [3]\tA. Kay, “About Kay,” Journal, 1999.||[3]End";
    assert_eq!(main_text(&d), left);
    // It goes with its last citation.
    remove(&mut d, 0);
    freshen(&mut d);
    let left = "[1]|[1]\tA. Ash, “About Ash,” Journal, 2003.|[2]\tA. Kay, “About Kay,” Journal, 1999.||[2]End";
    assert_eq!(main_text(&d), left);
}

#[test]
fn names_that_are_not_known_leave_the_list_alone() {
    let entry = |name: &str| format!("{name}, A. (2003). About {name}. Journal.");
    let rows = ["Ash", "Lee", "Poe"].map(entry);
    let body = |lee: String| {
        p(&cite_bare("Poe", "(Poe, 2003)"))
            + &p(&lee)
            + &p(&cite(&["Ash"], "(Ash, 2003)"))
            + &list_of(&rows.each_ref().map(String::as_str))
            + &p(&t("End"))
    };
    // The only one is what is left over.
    let mut d = cited_in(APA, &body(cite(&["Lee"], "(Lee, 2003)")));
    remove(&mut d, 1);
    freshen(&mut d);
    assert_eq!(main_text(&d), format!("(Poe, 2003)|(Ash, 2003)|{}|{}||End", rows[0], rows[2]));
    remove(&mut d, 0);
    freshen(&mut d);
    assert_eq!(main_text(&d), format!("(Ash, 2003)|{}||End", rows[0]));
    // Which one of two goes cannot be told.
    let mut d = cited_in(APA, &body(cite_bare("Lee", "(Lee, 2003)")));
    remove(&mut d, 1);
    freshen(&mut d);
    assert_eq!(main_text(&d), format!("(Poe, 2003)|(Ash, 2003)|{}||End", rows.join("|")));
}

#[test]
fn a_source_without_an_address_stays_in_its_citation() {
    let mut two = code(&["Poe", "Lee"], "(Lee, 2003; Poe, 2003)");
    let bare = two["citationItems"][1].as_object_mut().unwrap();
    bare.remove("uris");
    bare.remove("id");
    let mut d = cited_in(APA, &format!("<w:p>{}</w:p>", cite_with(&two, "(Lee, 2003; Poe, 2003)")));
    let c = d.snapshot().citations().remove(0);
    let cites: Vec<Cite> = c.citation.cites.iter().map(|c| Cite { locator: Some("5".into()), ..c.clone() }).collect();
    assert_eq!(cites.len(), 2);
    d.edit(None, |e| e.change_citation(&c, &cites, &mut Vec::new()).map(|()| None)).unwrap();
    freshen(&mut d);
    assert_eq!(text(&d), "(Lee, 2003, p. 5; Poe, 2003, p. 5)");
    let said = codes(&d)[0].to_string();
    assert!(said.contains("About Lee") && said.contains("About Poe"), "{said}");
}
