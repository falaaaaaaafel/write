//! What Write talks with outside of itself, and only when somebody pressed a button for it: a Zotero that runs on the
//! same computer, and doi.org.
use gpui::{App, Global};
use serde_json::{Value, json};
use std::{io, sync::Arc, time::Duration};
use ureq::{
    Agent, Body,
    http::Response,
    tls::{RootCerts, TlsConfig},
};
use write_doc::Errand;

/// Where these two are.
#[derive(Clone, Debug)]
pub struct Places {
    pub zotero: String,
    pub doi: String,
}

impl Global for Places {}

impl Places {
    pub fn of(cx: &App) -> Places {
        let usual = || Places { zotero: "http://127.0.0.1:23119".into(), doi: "https://doi.org".into() };
        cx.try_global::<Places>().cloned().unwrap_or_else(usual)
    }
}

/// Why nothing came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Zotero is not open.
    Closed,
    /// It still works on something else.
    Busy,
    /// It went away before it was through.
    Lost,
    /// Nobody has that DOI.
    Unknown,
    /// The DOI is somebody's, but what is behind it is not told in a way that programs can read.
    Untold,
    /// There is no way to doi.org now.
    Offline,
}

/// The most that is read of an answer.
const MOST: u64 = 4 << 20;

/// Something that asks on the web. `far` is for the internet, with its certificates and proxies.
fn agent(far: bool) -> Agent {
    let builder = Agent::config_builder()
        .http_status_as_error(false)
        .user_agent(concat!("Write/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(if far { 10 } else { 2 })));
    if !far {
        // Its answer comes when the writer is done with its window.
        return builder.proxy(None).max_redirects(0).build().new_agent();
    }
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .build();
    builder.timeout_global(Some(Duration::from_secs(25))).tls_config(tls).build().new_agent()
}

fn json_of(mut answer: Response<Body>) -> Option<Value> {
    let bytes = answer.body_mut().with_config().limit(MOST).read_to_vec().ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Asks Zotero for something and tells `hear` whatever it wants to know, until it is through. What `hear` returns is
/// its answer, and after nothing there is no more to say. This takes as long as the writer works with the windows of
/// Zotero.
pub fn talk(place: &str, errand: Errand, mut hear: impl FnMut(Value) -> Option<Value>) -> Result<(), Fault> {
    let agent = agent(false);
    let post = |path: &str, body: &Value| {
        let to = format!("{place}/connector/document/{path}");
        // It refuses what a page of the web could send.
        let ask = agent
            .post(to)
            .header("Content-Type", "application/json")
            .header("X-Zotero-Connector-API-Version", "2")
            .send(body.to_string());
        ask.map_err(|e| match e {
            ureq::Error::Io(e) if e.kind() == io::ErrorKind::ConnectionRefused => Fault::Closed,
            ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Timeout(_) => Fault::Closed,
            _ => Fault::Lost,
        })
    };
    let mut answer = post("execCommand", &json!({ "command": errand.command(), "docId": "write" }))?;
    loop {
        match answer.status().as_u16() {
            200 => {}
            503 => return Err(Fault::Busy),
            _ => return Err(Fault::Lost),
        }
        let said = json_of(answer).ok_or(Fault::Lost)?;
        let Some(say) = hear(said) else { return Ok(()) };
        answer = post("respond", &say).map_err(|_| Fault::Lost)?;
    }
}

/// What to say to Zotero after the writer stopped waiting for it. It has to come to its end, or else it would refuse
/// everybody from then on.
pub fn give_up(said: &Value) -> Option<Value> {
    match said["command"].as_str().unwrap_or_default() {
        "Document.complete" => None,
        "Document.activate" => Some(Value::Null),
        "Document.displayAlert" => Some(json!(0)),
        _ => Some(json!({ "error": "Alert", "message": "Write does not wait any more.", "stack": "" })),
    }
}

/// Asks what is behind a DOI, and gives that as it came. Only the DOI is sent.
pub fn look_up(place: &str, doi: &str) -> Result<Vec<u8>, Fault> {
    let sign = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' | b'~' | b'(' | b')' | b':' | b';' => {
            (b as char).to_string()
        }
        _ => format!("%{b:02X}"),
    };
    let path: String = doi.bytes().map(sign).collect();
    let ask = agent(true).get(format!("{place}/{path}")).header("Accept", "application/vnd.citationstyles.csl+json");
    let mut answer = ask.call().map_err(|e| {
        log::error!("looking up a DOI: {e}");
        Fault::Offline
    })?;
    match answer.status().as_u16() {
        200 => {}
        404 => return Err(Fault::Unknown),
        // It leads to a page for people.
        204 | 300 | 400..=499 => return Err(Fault::Untold),
        _ => return Err(Fault::Offline),
    }
    let bytes = answer.body_mut().with_config().limit(MOST).read_to_vec().map_err(|_| Fault::Offline)?;
    let told = bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{');
    if told { Ok(bytes) } else { Err(Fault::Untold) }
}
