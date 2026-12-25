//! A small XML tree that remembers where every element sat in its source text.
//!
//! Three things the usual crates do not give together are needed here: byte ranges, so untouched
//! content can be written back verbatim; prefix names such as `w:p` that mean the same thing in
//! every file; and parsing of fragments whose prefixes are declared elsewhere.
use crate::{Error, Result};
use quick_xml::{Reader, XmlVersion, events::Event};
use std::{fmt::Write, ops::Range};

/// Deeper nesting than this is refused. Real documents stay far below it.
const MAX_DEPTH: usize = 400;
/// An element takes some 200 bytes of memory, however short it is in the file. A part of ten thousand
/// pages stays below this.
const MAX_ELEMENTS: usize = 5_000_000;
/// Every name is looked up among the prefixes that are known where it stands.
const MAX_PREFIXES: usize = 1_000;

/// Prefixes used throughout the code, with the namespaces they stand for (transitional, strict).
const PREFIXES: &[(&str, &str)] = &[
    ("w", "http://schemas.openxmlformats.org/wordprocessingml/2006/main"),
    ("w", "http://purl.oclc.org/ooxml/wordprocessingml/main"),
    ("r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"),
    ("r", "http://purl.oclc.org/ooxml/officeDocument/relationships"),
    ("wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"),
    ("wp", "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing"),
    ("a", "http://schemas.openxmlformats.org/drawingml/2006/main"),
    ("a", "http://purl.oclc.org/ooxml/drawingml/main"),
    ("pic", "http://schemas.openxmlformats.org/drawingml/2006/picture"),
    ("pic", "http://purl.oclc.org/ooxml/drawingml/picture"),
    ("m", "http://schemas.openxmlformats.org/officeDocument/2006/math"),
    ("m", "http://purl.oclc.org/ooxml/officeDocument/math"),
    ("mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"),
    ("v", "urn:schemas-microsoft-com:vml"),
    ("o", "urn:schemas-microsoft-com:office:office"),
    ("w14", "http://schemas.microsoft.com/office/word/2010/wordml"),
    ("w15", "http://schemas.microsoft.com/office/word/2012/wordml"),
    ("wps", "http://schemas.microsoft.com/office/word/2010/wordprocessingShape"),
    ("wpg", "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"),
    ("wpc", "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas"),
    ("wp14", "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing"),
    ("xml", "http://www.w3.org/XML/1998/namespace"),
];

/// The transitional namespace for one of our prefixes.
pub fn namespace(prefix: &str) -> Option<&'static str> {
    PREFIXES.iter().find(|(p, _)| *p == prefix).map(|(_, uri)| *uri)
}

/// The first tag of a part that goes with one that begins like `head`: strict files have names of
/// their own.
pub(crate) fn root_like(name: &str, head: &str) -> String {
    let strict = head.contains("http://purl.oclc.org/ooxml/");
    let uri = |p: &str| PREFIXES.iter().filter(|(n, _)| *n == p).nth(usize::from(strict)).expect("both have two").1;
    format!("<{name} xmlns:w=\"{}\" xmlns:r=\"{}\">", uri("w"), uri("r"))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    El(El),
    Text(String),
}

#[derive(Clone, Debug, Default)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
    /// The whole element in the source text, tags included.
    pub range: Range<usize>,
    /// The source between the start and end tag. Empty for `<a/>`.
    pub inner: Range<usize>,
}

/// Equality ignores where the element came from.
impl PartialEq for El {
    fn eq(&self, o: &Self) -> bool {
        self.name == o.name && self.attrs == o.attrs && self.kids == o.kids
    }
}

impl El {
    pub fn new(name: &str) -> Self {
        El { name: name.into(), ..Default::default() }
    }
    pub fn with(mut self, attr: &str, value: impl ToString) -> Self {
        self.set(attr, value);
        self
    }
    pub fn child(mut self, kid: El) -> Self {
        self.kids.push(Node::El(kid));
        self
    }
    pub fn text_child(mut self, text: &str) -> Self {
        self.kids.push(Node::Text(text.into()));
        self
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    /// The `w:val` attribute, where most simple properties keep their value.
    pub fn val(&self) -> Option<&str> {
        self.attr("w:val")
    }
    pub fn set(&mut self, name: &str, value: impl ToString) {
        let value = value.to_string();
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some(a) => a.1 = value,
            None => self.attrs.push((name.into(), value)),
        }
    }
    pub fn unset(&mut self, name: &str) {
        self.attrs.retain(|(k, _)| k != name);
    }
    pub fn els(&self) -> impl Iterator<Item = &El> {
        self.kids.iter().filter_map(|n| match n {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }
    pub fn els_mut(&mut self) -> impl Iterator<Item = &mut El> {
        self.kids.iter_mut().filter_map(|n| match n {
            Node::El(e) => Some(e),
            Node::Text(_) => None,
        })
    }
    pub fn get(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.name == name)
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut El> {
        self.kids.iter_mut().find_map(|n| match n {
            Node::El(e) if e.name == name => Some(e),
            _ => None,
        })
    }
    /// Follows child names one level at a time.
    pub fn path(&self, names: &[&str]) -> Option<&El> {
        names.iter().try_fold(self, |e, n| e.get(n))
    }
    /// The first element with this name anywhere below, in document order.
    pub fn find(&self, name: &str) -> Option<&El> {
        self.els().find_map(|e| if e.name == name { Some(e) } else { e.find(name) })
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.collect_text(&mut s);
        s
    }
    fn collect_text(&self, out: &mut String) {
        for k in &self.kids {
            match k {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => e.collect_text(out),
            }
        }
    }
    /// The name without its prefix.
    pub fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }

    pub fn write(&self, out: &mut String) {
        self.write_open(out);
        if self.kids.is_empty() {
            out.truncate(out.len() - 1);
            out.push_str("/>");
            return;
        }
        for k in &self.kids {
            match k {
                Node::El(e) => e.write(out),
                Node::Text(t) => escape_text(t, out),
            }
        }
        let _ = write!(out, "</{}>", self.name);
    }
    /// Writes only the start tag.
    pub fn write_open(&self, out: &mut String) {
        let _ = write!(out, "<{}", self.name);
        for (k, v) in &self.attrs {
            let _ = write!(out, " {k}=\"");
            escape_attr(v, out);
            out.push('"');
        }
        out.push('>');
    }
}

impl std::fmt::Display for El {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = String::new();
        self.write(&mut s);
        f.write_str(&s)
    }
}

pub fn escape_text(t: &str, out: &mut String) {
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            c if legal(c) => out.push(c),
            _ => {}
        }
    }
}

fn escape_attr(t: &str, out: &mut String) {
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#9;"),
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            c if legal(c) => out.push(c),
            _ => {}
        }
    }
}

/// Characters XML 1.0 can carry at all. Anything else would make the file unreadable.
pub fn legal(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

/// A parsed part together with the text its ranges point into.
#[derive(Clone, Debug)]
pub struct Parsed {
    pub source: std::sync::Arc<str>,
    pub root: El,
}

impl Parsed {
    pub fn slice(&self, r: &Range<usize>) -> &str {
        &self.source[r.clone()]
    }
}

/// Parses a whole part. Files that bind our namespaces to other prefixes are rewritten first, so
/// `w:p` always means a Word paragraph and ranges always point at text that can be reused.
pub fn parse_part(bytes: &[u8]) -> Result<Parsed> {
    let text = decode(bytes)?;
    let (mut root, renamed) = parse(&text)?;
    if !renamed {
        return Ok(Parsed { source: text.into(), root });
    }
    let mut used = Vec::new();
    collect_prefixes(&root, &mut used);
    let strict = text.contains("http://purl.oclc.org/ooxml/");
    for p in used {
        let key = format!("xmlns:{p}");
        let uri = PREFIXES.iter().filter(|(q, _)| *q == p).map(|(_, u)| *u);
        let uri = if strict {
            uri.clone().find(|u| u.contains("purl.oclc.org")).or(uri.clone().next())
        } else {
            uri.clone().next()
        };
        if let (Some(uri), None, true) = (uri, root.attr(&key), p != "xml") {
            root.attrs.push((key, uri.into()));
        }
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    root.write(&mut out);
    let (root, _) = parse(&out)?;
    Ok(Parsed { source: out.into(), root })
}

/// Parses one element whose prefixes are ours but not declared, such as a stored property.
pub fn parse_fragment(text: &str) -> Result<El> {
    Ok(parse(text)?.0)
}

/// The prefixes of what came after the first version of these files, which not every program knows.
const NEWER: [&str; 3] = ["w14", "w15", "wp14"];

/// The start of a part, with a declaration for each of our prefixes that `body` uses and `head` does
/// not know. Content that came from elsewhere may bring them.
pub fn declare(head: &str, body: &str) -> String {
    let used = |p: &str| {
        [format!("<{p}:"), format!(" {p}:")].iter().any(|n| body.contains(n.as_str())) && used_undeclared(body, p)
    };
    let strict = head.contains("http://purl.oclc.org/ooxml/");
    let mut names = String::new();
    for (i, (p, uri)) in PREFIXES.iter().enumerate() {
        let second = i > 0 && PREFIXES[i - 1].0 == *p;
        let next = PREFIXES.get(i + 1).filter(|n| n.0 == *p);
        if second || *p == "xml" || head.contains(&format!("xmlns:{p}=")) || !used(p) {
            continue;
        }
        let uri = next.filter(|_| strict).map_or(uri, |n| &n.1);
        let _ = write!(names, " xmlns:{p}=\"{uri}\"");
    }
    // Programs that are older than such a part leave it out instead of refusing the file.
    let new: Vec<&str> = NEWER.into_iter().filter(|p| names.contains(&format!(" xmlns:{p}="))).collect();
    if !new.is_empty() && !head.contains(" mc:Ignorable=") {
        if !names.contains(" xmlns:mc=") && !head.contains("xmlns:mc=") {
            let _ = write!(names, " xmlns:mc=\"{}\"", namespace("mc").expect("we know it"));
        }
        let _ = write!(names, " mc:Ignorable=\"{}\"", new.join(" "));
    }
    let head = match head.split_once(" mc:Ignorable=\"") {
        Some((a, z)) if !new.is_empty() => &format!("{a} mc:Ignorable=\"{} {z}", new.join(" ")),
        _ => head,
    };
    // The root element is the first tag that is not a remark or an instruction.
    let root = head.match_indices('<').find(|(i, _)| !head[i + 1..].starts_with(['?', '!'])).map_or(0, |(i, _)| i);
    let end = head[root..].find(|c: char| c.is_ascii_whitespace() || c == '>').map_or(head.len(), |i| root + i);
    format!("{}{names}{}", &head[..end], &head[end..])
}

/// Whether a prefix is used anywhere outside the elements that declare it themselves.
fn used_undeclared(body: &str, prefix: &str) -> bool {
    let declares = format!("xmlns:{prefix}");
    let ours = |name: &str| name.strip_prefix(prefix).is_some_and(|r| r.starts_with(':'));
    let mut reader = Reader::from_str(body);
    reader.config_mut().check_end_names = false;
    // How many elements deep we are inside one that declares it.
    let mut inside = 0;
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) if inside > 0 => inside += 1,
            Ok(Event::End(_)) if inside > 0 => inside -= 1,
            Ok(ref event @ (Event::Start(ref tag) | Event::Empty(ref tag))) if inside == 0 => {
                let mut uses = ours(tag.name().as_ref());
                let mut declared = false;
                for a in tag.attributes().with_checks(false).flatten() {
                    uses |= ours(a.key.as_ref());
                    declared |= a.key.as_ref() == declares;
                }
                if uses && !declared {
                    return true;
                }
                inside = usize::from(declared && matches!(event, Event::Start(_)));
            }
            Ok(Event::Eof) => return false,
            Ok(_) => {}
            // What cannot be read gets the declaration, which does no harm.
            Err(_) => return true,
        }
    }
}

/// The names that the root element declares, by prefix.
pub fn declared(head: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, _) in head.match_indices("xmlns:") {
        let rest = &head[i + 6..];
        let Some((p, rest)) = rest.split_once('=') else { continue };
        let Some(q) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
        if let Some(uri) = rest[1..].split(q).next() {
            out.push((p.to_string(), uri.to_string()));
        }
    }
    out
}

fn collect_prefixes(e: &El, out: &mut Vec<String>) {
    let names = std::iter::once(&e.name).chain(e.attrs.iter().map(|(k, _)| k));
    for p in names.filter_map(|n| n.split_once(':').map(|(p, _)| p)) {
        if p != "xmlns" && !out.iter().any(|q| q == p) {
            out.push(p.into());
        }
    }
    e.els().for_each(|k| collect_prefixes(k, out));
}

fn decode(bytes: &[u8]) -> Result<String> {
    let utf16 = |b: &[u8], f: fn([u8; 2]) -> u16| {
        String::from_utf16(&b.as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>())
            .map_err(|e| Error::Xml(e.to_string()))
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => utf8(rest),
        _ => utf8(bytes),
    }
}

fn utf8(b: &[u8]) -> Result<String> {
    String::from_utf8(b.to_vec()).map_err(|e| Error::Xml(e.to_string()))
}

fn canonical(uri: &str) -> Option<&'static str> {
    PREFIXES.iter().find(|(_, u)| *u == uri).map(|(p, _)| *p)
}

/// Returns the root element and whether any name had to change prefix.
fn parse(text: &str) -> Result<(El, bool)> {
    let bad = |e: String| Error::Xml(e);
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<El> = vec![El::default()];
    // Namespace bindings with the depth that declared them.
    let mut scope: Vec<(usize, String, String)> = Vec::new();
    let (mut renamed, mut count) = (false, 0);
    loop {
        let start = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|e| bad(e.to_string()))?;
        let end = reader.buffer_position() as usize;
        match event {
            Event::Start(ref tag) | Event::Empty(ref tag) => {
                let depth = stack.len();
                if depth > MAX_DEPTH {
                    return Err(bad("elements are nested too deeply".into()));
                }
                count += 1;
                if count > MAX_ELEMENTS {
                    return Err(Error::TooLarge);
                }
                let mut el =
                    El { name: tag.name().as_ref().to_string(), range: start..end, inner: end..end, ..El::default() };
                for a in tag.attributes().with_checks(false) {
                    let a = a.map_err(|e| bad(e.to_string()))?;
                    let v = a.normalized_value(XmlVersion::Implicit1_0).map_err(|e| bad(e.to_string()))?;
                    let k = a.key.as_ref().to_string();
                    if k == "xmlns" || k.starts_with("xmlns:") {
                        scope.push((depth, k.strip_prefix("xmlns:").unwrap_or("").into(), v.to_string()));
                        if scope.len() > MAX_PREFIXES {
                            return Err(Error::TooLarge);
                        }
                    }
                    el.attrs.push((k, v.into_owned()));
                }
                let rename = |name: &str, is_attr: bool| -> Option<String> {
                    let (p, local) = name.split_once(':').unwrap_or(("", name));
                    if (is_attr && p.is_empty()) || p == "xmlns" || p == "xml" {
                        return None;
                    }
                    let uri = scope.iter().rev().find(|(_, q, _)| q == p)?;
                    let want = canonical(&uri.2)?;
                    (want != p).then(|| format!("{want}:{local}"))
                };
                if let Some(n) = rename(&el.name, false) {
                    (el.name, renamed) = (n, true);
                }
                for (k, _) in &mut el.attrs {
                    if let Some(n) = rename(k, true) {
                        (*k, renamed) = (n, true);
                    }
                }
                if matches!(event, Event::Empty(_)) {
                    scope.retain(|(d, ..)| *d < depth);
                    stack.last_mut().expect("the outer level is never popped").kids.push(Node::El(el));
                } else {
                    stack.push(el);
                }
            }
            Event::End(_) => {
                let depth = stack.len() - 1;
                let mut el = stack.pop().expect("quick-xml checks that tags are paired");
                scope.retain(|(d, ..)| *d < depth);
                el.inner.end = start;
                el.range.end = end;
                stack.last_mut().ok_or_else(|| bad("unexpected end tag".into()))?.kids.push(Node::El(el));
            }
            Event::Text(t) => push_text(&mut stack, &t.xml_content(XmlVersion::Implicit1_0)),
            Event::CData(t) => push_text(&mut stack, &t.xml_content(XmlVersion::Implicit1_0)),
            Event::GeneralRef(r) => {
                let c = match r.as_ref() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => r.resolve_char_ref().map_err(|e| bad(e.to_string()))?,
                };
                let c = c.ok_or_else(|| bad(format!("unknown entity &{};", r.as_ref())))?;
                push_text(&mut stack, c.encode_utf8(&mut [0; 4]));
            }
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    if stack.len() != 1 {
        return Err(bad("the file ends inside an element".into()));
    }
    let top = stack.pop().expect("length checked above");
    let root = top.kids.into_iter().find_map(|n| match n {
        Node::El(e) => Some(e),
        Node::Text(_) => None,
    });
    Ok((root.ok_or_else(|| bad("no root element".into()))?, renamed))
}

fn push_text(stack: &mut [El], t: &str) {
    // Text outside the root element is only whitespace.
    if stack.len() < 2 || t.is_empty() {
        return;
    }
    let kids = &mut stack.last_mut().expect("length checked above").kids;
    match kids.last_mut() {
        Some(Node::Text(prev)) => prev.push_str(t),
        _ => kids.push(Node::Text(t.into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_missing_is_declared() {
        let head = "<?xml version=\"1.0\"?><w:p xmlns:w=\"x\">";
        let own = "<w:r><a:b xmlns:a=\"y\"><a:c a:d=\"1\"><a:e/></a:c></a:b><w:t/></w:r>";
        assert_eq!(declare(head, own), head);
        let new = declare(head, &format!("{own}<a:f/>"));
        assert!(new.contains("xmlns:a=\"http"), "{new}");
        assert_eq!(declare(head, "<w:t>as in a:b</w:t>"), head);
        assert!(declare(head, "<w:r r:id=\"1\"/>").contains("xmlns:r="));
    }

    #[test]
    fn what_older_programs_do_not_know_can_be_left_out() {
        let new = declare("<w:p xmlns:w=\"x\">", "<w15:a/>");
        assert!(new.contains(" xmlns:mc=\"http") && new.contains(" mc:Ignorable=\"w15\""), "{new}");
        let head = "<w:p xmlns:w=\"x\" xmlns:mc=\"y\" xmlns:w14=\"z\" mc:Ignorable=\"w14\">";
        assert_eq!(declare(head, "<w14:a/>"), head);
        assert!(declare(head, "<w15:a/>").contains(" mc:Ignorable=\"w15 w14\""));
    }

    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

    #[test]
    fn ranges_point_at_the_exact_source() {
        let src =
            format!("<?xml version=\"1.0\"?>\n<w:body xmlns:w=\"{W}\"><w:p  a='1'><w:r/>x &amp; y</w:p></w:body>");
        let d = parse_part(src.as_bytes()).unwrap();
        let p = d.root.get("w:p").unwrap();
        assert_eq!(d.slice(&p.range), "<w:p  a='1'><w:r/>x &amp; y</w:p>");
        assert_eq!(d.slice(&p.inner), "<w:r/>x &amp; y");
        assert_eq!(p.text(), "x & y");
    }

    #[test]
    fn unusual_prefixes_become_ours() {
        let src = format!("<body xmlns=\"{W}\" xmlns:q=\"{W}\"><p q:id=\"3\" plain=\"4\"/></body>");
        let d = parse_part(src.as_bytes()).unwrap();
        let p = d.root.get("w:p").unwrap();
        assert_eq!((p.attr("w:id"), p.attr("plain")), (Some("3"), Some("4")));
        assert_eq!(d.slice(&p.range), "<w:p w:id=\"3\" plain=\"4\"/>");
        assert_eq!(d.root.attr("xmlns:w"), Some(W));
    }

    #[test]
    fn escaping_survives_a_round_trip() {
        let e = El::new("w:t").with("w:val", "a\"<&\t\n").text_child("1 < 2 & 3 > 2\u{1}");
        let back = parse_fragment(&e.to_string()).unwrap();
        assert_eq!(back.val(), Some("a\"<&\t\n"));
        assert_eq!(back.text(), "1 < 2 & 3 > 2");
    }

    #[test]
    fn hostile_input_is_refused_not_followed() {
        assert!(parse_fragment(&("<a>".repeat(5000) + &"</a>".repeat(5000))).is_err());
        assert!(parse_fragment("<!DOCTYPE a [<!ENTITY x \"boom\">]><a>&x;</a>").is_err());
        assert!(parse_fragment("<a><b></a>").is_err());
        assert!(parse_fragment("<a>").is_err());
    }

    #[test]
    fn utf16_parts_are_read() {
        let mut b = vec![0xFF, 0xFE];
        b.extend("<a>é</a>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(parse_part(&b).unwrap().root.text(), "é");
    }
}
