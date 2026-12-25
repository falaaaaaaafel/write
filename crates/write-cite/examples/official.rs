//! Runs the official tests of the Citation Style Language and says which of them come out as they should.
//!
//! `cargo run --example official -p write-cite -- <folder with the tests> [part of a name] [-v]`
//!
//! The tests are in `processor-tests/humans` of <https://github.com/citation-style-language/test-suite>. They have no
//! licence that lets them be handed on, so they are not here. It fails when a test does not come out that is not in
//! `tests/official-known.txt`, or when one that is there does.
use serde_json::Value;
use std::collections::HashMap;
use write_cite::{Citation, Cite, Display, Item, Looks, Place, Run, Shelf, Style, Works};

fn sections(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut open: Option<(String, Vec<&str>)> = None;
    let name = |l: &str, a: char| {
        let s = l.trim();
        let bare = s.trim_matches(['>', '<', '=', ' ']);
        (s.starts_with(a)
            && s.contains('=')
            && !bare.is_empty()
            && bare.chars().all(|c| c.is_ascii_uppercase() || c == '-'))
        .then(|| bare.to_string())
    };
    for l in text.lines() {
        if let Some((n, lines)) = &mut open {
            if name(l, '<').as_ref() == Some(n) {
                out.insert(n.clone(), lines.join("\n"));
                open = None;
            } else {
                lines.push(l);
            }
        } else if let Some(n) = name(l, '>') {
            open = Some((n, Vec::new()));
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut s = s.to_string();
    for (a, b) in [("&#60;", "<"), ("&#62;", ">"), ("&lt;", "<"), ("&gt;", ">"), ("&#38;", "&"), ("&amp;", "&")] {
        s = s.replace(a, b);
    }
    s
}

/// Reads what a test expects as runs.
fn html(s: &str) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut open: Vec<(Looks, Option<Display>)> = vec![Default::default()];
    let mut add = |text: String, (looks, display): (Looks, Option<Display>)| {
        if text.is_empty() {
            return;
        }
        match out.last_mut().filter(|r| r.looks == looks && r.display == display) {
            Some(r) => r.text += &text,
            None => out.push(Run { text, looks, display }),
        }
    };
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        let now = *open.last().unwrap();
        add(unescape(&rest[..at]), now);
        let Some(end) = rest[at..].find('>') else { break };
        let tag = &rest[at..at + end + 1];
        rest = &rest[at + end + 1..];
        if tag.starts_with("</") {
            if open.len() > 1 {
                open.pop();
            }
            continue;
        }
        let (mut l, mut d) = now;
        if tag == "<i>" || tag.contains("font-style:italic") || tag.contains("font-style:oblique") {
            l.italic = true;
        } else if tag == "<b>" || tag.contains("font-weight:bold") {
            l.bold = true;
        } else if tag == "<sup>" {
            (l.raised, l.lowered) = (true, false);
        } else if tag == "<sub>" {
            (l.raised, l.lowered) = (false, true);
        } else if tag.contains("font-style:normal") {
            l.italic = false;
        } else if tag.contains("font-weight:normal") {
            l.bold = false;
        } else if tag.contains("font-variant:small-caps") {
            l.small_caps = true;
        } else if tag.contains("font-variant:normal") {
            l.small_caps = false;
        } else if tag.contains("text-decoration:underline") {
            l.underline = true;
        } else if tag.contains("text-decoration:none") {
            l.underline = false;
        } else if tag.contains("baseline") {
            (l.raised, l.lowered) = (false, false);
        } else if tag.contains("csl-left-margin") {
            d = Some(Display::LeftMargin);
        } else if tag.contains("csl-right-inline") {
            d = Some(Display::RightInline);
        } else if tag.contains("csl-block") {
            d = Some(Display::Block);
        } else if tag.contains("csl-indent") {
            d = Some(Display::Indent);
        }
        open.push((l, d));
    }
    add(unescape(rest), *open.last().unwrap());
    out
}

fn show(runs: &[Run]) -> String {
    let mut out = String::new();
    let mut before = None;
    for r in runs {
        if r.display != before {
            out += &format!("|{}|", r.display.map_or("none".into(), |d| format!("{d:?}")));
            before = r.display;
        }
        let l = r.looks;
        let marks: String = [
            (l.italic, 'i'),
            (l.bold, 'b'),
            (l.small_caps, 's'),
            (l.underline, 'u'),
            (l.raised, '^'),
            (l.lowered, '_'),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, c)| *c)
        .collect();
        if marks.is_empty() { out += &r.text } else { out += &format!("{{{marks}:{}}}", r.text) }
    }
    out
}

/// Entries of a list: in blocks, the space around them does not count.
fn entries(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in s.split("<div class=\"csl-entry\">").skip(1) {
        let mut e = e.trim_end();
        e = e.strip_suffix("</div>").unwrap_or(e).trim_end();
        let blocks = e.contains("<div");
        // The last entry ends with the list too.
        let opens = e.matches("<div").count();
        while e.matches("</div>").count() > opens {
            e = e.strip_suffix("</div>").unwrap_or(e).trim_end();
        }
        let e = if blocks {
            e.lines().map(str::trim).collect::<Vec<_>>().join("").trim().to_string()
        } else {
            e.to_string()
        };
        out.push(show(&html(&e)));
    }
    out
}

fn cite(v: &Value) -> Cite {
    let text = |n: &str| match v.get(n) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    };
    let on = |n: &str| v.get(n).is_some_and(|v| v.as_bool().unwrap_or(v.as_i64() == Some(1)));
    Cite {
        id: text("id").unwrap_or_default(),
        locator: text("locator"),
        label: text("label"),
        prefix: text("prefix").unwrap_or_default(),
        suffix: text("suffix").unwrap_or_default(),
        suppress_author: on("suppress-author"),
        author_only: on("author-only"),
        place: v.get("position").and_then(Value::as_u64).map(|p| match p {
            0 => Place::First,
            1 => Place::Subsequent,
            2 => Place::Ibid,
            _ => Place::IbidWithLocator,
        }),
        near: on("near-note"),
    }
}

fn run(text: &str) -> Result<(String, String), String> {
    let s = sections(text);
    let get = |n: &str| s.get(n).map(|s| s.trim_matches('\n').to_string());
    let want = get("RESULT").ok_or("no result")?;
    let style = Style::read(&get("CSL").ok_or("no style")?).map_err(|e| e.to_string())?;
    let locale = Shelf::get().locale(&style, "en-US");
    let input: Value = serde_json::from_str(&get("INPUT").ok_or("no input")?).map_err(|e| e.to_string())?;
    let items: Vec<Item> = input.as_array().ok_or("no items")?.iter().filter_map(Item::read).collect();
    let mut ids: Vec<String> = Vec::new();
    for i in items.iter().map(Item::id) {
        if !ids.contains(&i) {
            ids.push(i);
        }
    }
    let works = Works::new(&style, &locale, &items);
    let mode = get("MODE").unwrap_or_default().trim().to_string();
    let citations =
        get("CITATIONS").map(|c| serde_json::from_str::<Value>(&c)).transpose().map_err(|e| e.to_string())?;
    if let Some(all) = citations {
        // Each step puts one citation in; the last one shows what changed.
        let mut now: Vec<(String, Citation)> = Vec::new();
        let mut before: Vec<(String, String)> = Vec::new();
        let steps = all.as_array().ok_or("no citations")?;
        let mut last = String::new();
        let mut entries_now = Vec::new();
        for (n, step) in steps.iter().enumerate() {
            let c = &step[0];
            let id = c["citationID"].as_str().unwrap_or("").to_string();
            let note = c["properties"]["noteIndex"].as_u64().unwrap_or(0) as u32;
            let cites = c["citationItems"].as_array().ok_or("no cites")?.iter().map(cite).collect();
            let one = Citation { cites, note, unsorted: c["properties"]["unsorted"].as_bool().unwrap_or(false) };
            let mut next = Vec::new();
            let find = |id: &str| now.iter().find(|(i, _)| i == id).map(|(_, c)| c.clone());
            for (side, own) in [(&step[1], true), (&step[2], false)] {
                for p in side.as_array().into_iter().flatten() {
                    if let Some(c) = find(p[0].as_str().unwrap_or("")) {
                        let note = p[1].as_u64().unwrap_or(0) as u32;
                        next.push((p[0].as_str().unwrap_or("").to_string(), Citation { note, ..c }));
                    }
                }
                if own {
                    next.push((id.clone(), one.clone()));
                }
            }
            now = next;
            let citations: Vec<Citation> = now.iter().map(|(_, c)| c.clone()).collect();
            let list = works.list(&citations, &[]);
            let after: Vec<(String, String)> =
                now.iter().enumerate().map(|(n, (id, _))| (id.clone(), show(&list.citation(n)))).collect();
            if n + 1 == steps.len() {
                let lines = after.iter().enumerate().map(|(n, (i, t))| {
                    let same = i != &id && before.iter().any(|b| b.0 == *i && b.1 == *t);
                    format!("{}[{n}] {t}", if same { ".." } else { ">>" })
                });
                last = lines.collect::<Vec<_>>().join("\n");
                entries_now = list.entries(&[]).iter().map(|e| show(&e.runs)).collect();
            }
            before = after;
        }
        if mode == "bibliography" {
            return Ok((entries(&want).join("\n"), entries_now.join("\n")));
        }
        // Which ones changed is left out: what is compared here is only what they say.
        let bare =
            |s: &str| s.lines().map(|l| l.trim_start_matches(['.', '>']).to_string()).collect::<Vec<_>>().join("\n");
        let want = bare(&want).lines().map(|l| show(&html(l))).collect::<Vec<_>>().join("\n");
        return Ok((want, bare(&last)));
    }
    if mode == "bibliography" {
        let list = works.list(&[], &ids);
        let got: Vec<String> = list.entries(&[]).iter().map(|e| show(&e.runs)).collect();
        return Ok((entries(&want).join("\n"), got.join("\n")));
    }
    let list = works.list(&[], &ids);
    let sets = match get("CITATION-ITEMS") {
        Some(c) => serde_json::from_str::<Value>(&c).map_err(|e| e.to_string())?,
        None => Value::Array(vec![Value::Array(list.sources().map(|i| serde_json::json!({ "id": i })).collect())]),
    };
    let mut got = Vec::new();
    for set in sets.as_array().ok_or("no sets")? {
        let cites = set.as_array().ok_or("no set")?.iter().map(cite).collect();
        got.push(show(&list.preview(&Citation { cites, ..Citation::default() })));
    }
    Ok((show(&html(&want)), got.join("\n")))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verbose = args.iter().any(|a| a == "-v");
    let args: Vec<&String> = args.iter().filter(|a| *a != "-v").collect();
    let (folder, part) = (args[0], args.get(1).map_or("", |s| s.as_str()));
    let known: Vec<&str> =
        include_str!("../tests/official-known.txt").lines().filter_map(|l| l.split_whitespace().next()).collect();
    let mut other = 0;
    let mut files: Vec<_> =
        std::fs::read_dir(folder).expect("the folder with the tests").flatten().map(|f| f.path()).collect();
    files.sort();
    let mut groups: Vec<(String, usize, usize)> = Vec::new();
    std::panic::set_hook(Box::new(|_| {}));
    for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "txt")) {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        if !name.contains(part) {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let result = std::panic::catch_unwind(|| run(&text)).unwrap_or(Err("it stopped".into()));
        let good = matches!(&result, Ok((a, b)) if a == b);
        let group = name.split('_').next().unwrap_or("").to_string();
        match groups.iter_mut().find(|g| g.0 == group) {
            Some(g) => {
                g.1 += usize::from(good);
                g.2 += 1
            }
            None => groups.push((group, usize::from(good), 1)),
        }
        let is_known = known.contains(&name.as_str());
        if good == is_known {
            other += 1;
            println!("{name} is {}", if good { "good now" } else { "not good" });
        }
        if !good {
            println!("- {name}");
            if verbose {
                match result {
                    Ok((a, b)) => println!("want {a}\ngot  {b}"),
                    Err(e) => println!("     {e}"),
                }
            }
        }
    }
    let sum = |f: fn(&(String, usize, usize)) -> usize| groups.iter().map(f).sum::<usize>();
    println!("{}", groups.iter().map(|g| format!("{} {}/{}", g.0, g.1, g.2)).collect::<Vec<_>>().join(", "));
    println!("{} of {}", sum(|g| g.1), sum(|g| g.2));
    if other > 0 {
        println!("{other} are not as in the list");
        std::process::exit(1);
    }
}
