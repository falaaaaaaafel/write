//! Rich text as Zotero gives it to programs that it talks with over HTTP.
use crate::{
    Display,
    run::{Looks, Run},
};

type Switch = fn(&mut Looks) -> &mut bool;

/// The tags of the looks, in the order in which they stand around a text.
const LOOKS: [(Switch, &str, &str); 6] = [
    (|l| &mut l.italic, "<i>", "</i>"),
    (|l| &mut l.bold, "<b>", "</b>"),
    (|l| &mut l.small_caps, "<span style=\"font-variant:small-caps;\">", "</span>"),
    (|l| &mut l.underline, "<span style=\"text-decoration:underline;\">", "</span>"),
    (|l| &mut l.raised, "<sup>", "</sup>"),
    (|l| &mut l.lowered, "<sub>", "</sub>"),
];

/// The classes of the parts of an entry.
const PARTS: [(&str, Display); 4] = [
    ("csl-block", Display::Block),
    ("csl-left-margin", Display::LeftMargin),
    ("csl-right-inline", Display::RightInline),
    ("csl-indent", Display::Indent),
];

/// Writes text as Zotero does, so that it finds what it would have written itself.
pub fn to_html(runs: &[Run]) -> String {
    let mut out = String::new();
    for r in runs {
        let on: Vec<_> = LOOKS.iter().filter(|(of, ..)| *of(&mut r.looks.clone())).collect();
        on.iter().for_each(|l| out.push_str(l.1));
        for c in r.text.chars() {
            match c {
                '&' | '<' | '>' => out.push_str(&format!("&#{};", c as u32)),
                _ => out.push(c),
            }
        }
        on.iter().rev().for_each(|l| out.push_str(l.2));
    }
    out
}

/// What holds inside a tag.
#[derive(Clone, Copy, Default)]
struct State {
    looks: Looks,
    display: Option<Display>,
}

/// Reads rich text. What it has beyond [`Looks`] is left out.
pub fn from_html(html: &str) -> Vec<Run> {
    entries_from_html(html).into_iter().flatten().collect()
}

/// Reads the entries of a list of sources. A text that is no list is one entry.
pub fn entries_from_html(html: &str) -> Vec<Vec<Run>> {
    let mut out: Vec<Vec<Run>> = Vec::new();
    let mut now = State::default();
    // The names of the tags that are open, with what held before them.
    let mut held: Vec<(String, State)> = Vec::new();
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        if let Some((tag, after)) = tag(rest) {
            rest = after;
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default().to_lowercase();
            if let Some(name) = tag.strip_prefix('/').map(|n| n.trim().to_lowercase()) {
                if let Some(at) = held.iter().rposition(|h| h.0 == name) {
                    now = held[at].1;
                    held.truncate(at);
                }
            } else if name == "br" {
                add(&mut out, "\n", &now);
            } else if !name.starts_with('!') && !tag.ends_with('/') {
                held.push((name.clone(), now));
                if tag.contains("csl-entry") {
                    out.push(Vec::new());
                }
                now = opened(&name, tag, now);
            }
            continue;
        }
        let (text, after) = match sign(rest) {
            Some((sign, after)) => (sign.to_string(), after),
            None => {
                let end = rest[c.len_utf8()..].find(['<', '&']).map_or(rest.len(), |at| at + c.len_utf8());
                (rest[..end].to_string(), &rest[end..])
            }
        };
        rest = after;
        // Between the parts of a list there are new lines, which are only for those who read its code.
        if !(text.contains('\n') && text.trim().is_empty()) {
            add(&mut out, &text, &now);
        }
    }
    out.retain(|e| !e.is_empty());
    out
}

fn add(out: &mut Vec<Vec<Run>>, text: &str, now: &State) {
    if out.is_empty() {
        out.push(Vec::new());
    }
    let entry = out.last_mut().expect("there is one");
    match entry.last_mut().filter(|r| r.looks == now.looks && r.display == now.display) {
        Some(r) => r.text.push_str(text),
        None => entry.push(Run { text: text.into(), looks: now.looks, display: now.display }),
    }
}

/// What is inside a tag, if one begins the text, and what comes after it.
fn tag(text: &str) -> Option<(&str, &str)> {
    let inside = text.strip_prefix('<')?;
    if let Some(remark) = inside.strip_prefix("!--") {
        return Some(("!", remark.split_once("-->").map_or("", |r| r.1)));
    }
    inside.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/').then_some(())?;
    inside.split_once('>')
}

/// The sign that a name or a number between `&` and `;` stands for, if one begins the text.
fn sign(text: &str) -> Option<(char, &str)> {
    let (name, after) = text.strip_prefix('&')?.split_once(';')?;
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => number.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    };
    Some((c, after))
}

/// What holds inside a tag that opens.
fn opened(name: &str, tag: &str, before: State) -> State {
    let State { mut looks, mut display } = before;
    let says = |what: &str| tag.split_whitespace().collect::<String>().contains(what);
    match name {
        "i" | "em" => looks.italic = true,
        "b" | "strong" => looks.bold = true,
        "u" => looks.underline = true,
        "sup" => (looks.raised, looks.lowered) = (true, false),
        "sub" => (looks.raised, looks.lowered) = (false, true),
        "span" => {
            for (what, on, of) in [
                ("font-style:italic", true, LOOKS[0].0),
                ("font-style:normal", false, LOOKS[0].0),
                ("font-weight:bold", true, LOOKS[1].0),
                ("font-weight:normal", false, LOOKS[1].0),
                ("font-variant:small-caps", true, LOOKS[2].0),
                ("font-variant:normal", false, LOOKS[2].0),
                ("text-decoration:underline", true, LOOKS[3].0),
                ("text-decoration:none", false, LOOKS[3].0),
            ] {
                if says(what) {
                    *of(&mut looks) = on;
                }
            }
            if says("\"baseline\"") {
                (looks.raised, looks.lowered) = (false, false);
            }
        }
        "div" => display = PARTS.iter().find(|p| tag.contains(p.0)).map(|p| p.1).or(display),
        _ => {}
    }
    State { looks, display }
}
