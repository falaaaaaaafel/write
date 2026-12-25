//! Talking with a Zotero on the same computer, and asking for a DOI, against servers that a test runs.
#[path = "util/server.rs"]
mod server;
use serde_json::{Value, json};
use server::{listen, nobody};
use std::thread;
use write_app::net::{Fault, give_up, look_up, talk};
use write_doc::Errand;

#[test]
fn zotero_asks_until_it_is_through() {
    let (place, heard) = listen();
    let zotero = thread::spawn(move || {
        let first = heard.recv().unwrap();
        assert!(first.head.starts_with("post /connector/document/execcommand "), "{}", first.head);
        assert!(first.head.contains("x-zotero-connector-api-version: 2"), "{}", first.head);
        assert!(first.head.contains("content-type: application/json"), "{}", first.head);
        assert_eq!(first.body, json!({ "command": "addEditCitation", "docId": "write" }));
        first.answer("200 OK", "", r#"{"command":"Document.getFields","arguments":["write","é"]}"#);
        let next = heard.recv().unwrap();
        assert!(next.head.starts_with("post /connector/document/respond "), "{}", next.head);
        assert_eq!(next.body, json!([{ "id": "field0" }]));
        next.answer("200 OK", "", r#"{"command":"Document.activate","arguments":["write"]}"#);
        let next = heard.recv().unwrap();
        assert_eq!(next.body, Value::Null);
        next.answer("200 OK", "", r#"{"command":"Document.complete","arguments":["write"]}"#);
    });
    let mut said = Vec::new();
    let done = talk(&place, Errand::Cite, |v| {
        said.push(v["command"].as_str().unwrap().to_string());
        match said.len() {
            1 => Some(json!([{ "id": "field0" }])),
            2 => Some(Value::Null),
            _ => None,
        }
    });
    assert_eq!(done, Ok(()));
    assert_eq!(said, ["Document.getFields", "Document.activate", "Document.complete"]);
    zotero.join().unwrap();
}

#[test]
fn zotero_may_not_be_there() {
    let never = |_| panic!("there is nothing to hear");
    assert_eq!(talk(&nobody(), Errand::Style, never), Err(Fault::Closed));
    let (place, heard) = listen();
    thread::spawn(move || {
        heard.recv().unwrap().answer("503 Service Unavailable", "", "Integration transaction is already in progress");
        heard.recv().unwrap().answer("404 Not Found", "", "No endpoint found");
        heard.recv().unwrap().answer("200 OK", "", r#"{"command":"Document.activate","arguments":[]}"#);
        // It is closed while it waits for an answer.
        drop(heard.recv().unwrap());
    });
    assert_eq!(talk(&place, Errand::Style, never), Err(Fault::Busy));
    assert_eq!(talk(&place, Errand::Style, never), Err(Fault::Lost));
    assert_eq!(talk(&place, Errand::Style, |_| Some(Value::Null)), Err(Fault::Lost));
}

#[test]
fn zotero_comes_to_its_end_when_nobody_waits() {
    let say = |command: &str| give_up(&json!({ "command": command, "arguments": ["write"] }));
    assert_eq!(say("Field.setText").unwrap()["error"], "Alert");
    assert_eq!(say("Document.displayAlert"), Some(json!(0)));
    assert_eq!(say("Document.activate"), Some(Value::Null));
    assert_eq!(say("Document.complete"), None);
}

#[test]
fn a_doi_is_looked_up() {
    let (place, heard) = listen();
    let there = place.clone();
    let service = thread::spawn(move || {
        let first = heard.recv().unwrap();
        assert!(first.head.starts_with("get /10.1000/ab%3cc%3e(12)%23%c3%a9 "), "{}", first.head);
        assert!(first.head.contains("accept: application/vnd.citationstyles.csl+json"), "{}", first.head);
        // Nothing but the DOI goes out.
        let lines: Vec<_> = first.head.lines().skip(1).filter_map(|l| l.split_once(": ")).map(|l| l.0).collect();
        assert!(lines.iter().all(|l| ["host", "user-agent", "accept", "accept-encoding"].contains(l)), "{lines:?}");
        first.answer("302 Found", &format!("Location: {there}/v1/works\r\n"), "");
        let next = heard.recv().unwrap();
        assert!(next.head.starts_with("get /v1/works "), "{}", next.head);
        assert!(next.head.contains("accept: application/vnd.citationstyles.csl+json"), "{}", next.head);
        next.answer("200 OK", "", r#"{"type":"book"}"#);
        heard.recv().unwrap().answer("404 Not Found", "", "<html>DOI not found</html>");
        heard.recv().unwrap().answer("406 Not Acceptable", "", "");
        heard.recv().unwrap().answer("200 OK", "", "<html>A page for people</html>");
        heard.recv().unwrap().answer("500 Internal Server Error", "", "");
    });
    assert_eq!(look_up(&place, "10.1000/ab<c>(12)#é"), Ok(br#"{"type":"book"}"#.to_vec()));
    for want in [Fault::Unknown, Fault::Untold, Fault::Untold, Fault::Offline] {
        assert_eq!(look_up(&place, "10.1000/1"), Err(want));
    }
    assert_eq!(look_up(&nobody(), "10.1000/1"), Err(Fault::Offline));
    service.join().unwrap();
}
