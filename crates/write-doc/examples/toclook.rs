//! Writes the tables of contents of documents anew, and compares how the lines look with how Word made them. Says
//! too when a second time changes something again.
//!
//! `cargo run --release -p write-doc --example toclook -- list.txt`, with one document on each line of the list.
use std::collections::BTreeMap;
use write_doc::{
    Document, Pos,
    format::Formats,
    refs::{PageAt, Refs},
    xml::El,
};

fn squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The lines of all tables: what each says without its page, and how it looks.
fn lines(d: &Document) -> Vec<(String, BTreeMap<&'static str, String>)> {
    let snap = d.snapshot();
    let formats = Formats::new(snap);
    let refs = Refs::new(snap, &formats, &|_| None);
    let paras = snap.body().paras();
    let mut out = Vec::new();
    for f in refs.fields().iter().filter(|f| f.name() == "TOC") {
        let place = |id| paras.iter().position(|q| q.id == id);
        let (Some(from), Some(to)) = (place(f.result.start.para), place(f.result.end.para)) else { continue };
        for (i, p) in paras.iter().enumerate().take(to + 1).skip(from) {
            let start = if i == from { f.result.start.at } else { 0 };
            let end = if i == to { f.result.end.at } else { p.len() };
            let page = p.fields().into_iter().find(|f| f.name() == "PAGEREF" && f.range.start >= start);
            let until = page.as_ref().map_or(end, |f| f.range.start);
            let text = squeeze(&p.plain_in(start..until));
            if text.is_empty() {
                continue;
            }
            let mut look = BTreeMap::new();
            let style = p.props.el("pStyle").and_then(|e| e.val().map(str::to_string));
            look.insert("style", style.unwrap_or_default());
            let tabs = p.props.el("tabs");
            for kind in ["left", "right"] {
                let all = tabs.iter().flat_map(|t| t.els()).filter(|e| e.attr("w:val") == Some(kind));
                let say = |e: &El| format!("{} {} ", e.attr("w:leader").unwrap_or(""), e.attr("w:pos").unwrap_or(""));
                look.insert(kind, all.map(say).collect());
            }
            let others = p.props.iter().filter(|(k, _)| !["pStyle", "tabs", "rPr"].contains(k));
            look.insert("others", others.map(|(_, v)| v).collect());
            let mut runs = String::new();
            for (at, c) in p.seen_in(start..until) {
                let props: String = p.run_at(at).unwrap().props.iter().map(|(_, v)| v).collect();
                let sign = if c == '\t' { "tab" } else { "text" };
                let say = format!("{sign}{props} ");
                if !runs.ends_with(&say) {
                    runs += &say;
                }
            }
            look.insert("runs", runs);
            look.insert(
                "code",
                page.map(|f| f.code.split_whitespace().last().unwrap_or("").into()).unwrap_or_default(),
            );
            let objects = p.spans().filter(|(at, _)| (start..end).contains(at)).filter_map(|(_, r)| r.obj.as_ref());
            let objects =
                objects.filter(|o| !matches!(o.name(), "w:fldChar" | "w:instrText" | "w:lastRenderedPageBreak"));
            look.insert("objects", objects.map(|o| o.name().to_string() + " ").collect());
            out.push((text, look));
        }
    }
    out
}

/// Brings all fields up to date, and writes the table that begins here anew.
fn renew(d: &mut Document, table: Option<Pos>, name: &str) -> usize {
    let formats = Formats::new(d.snapshot());
    let page = |_| Some(PageAt { page: 0, number: 1, format: "decimal".into(), chapter: "".into() });
    let mut moved = 0;
    let done = d.edit(None, |e| {
        moved = e.freshen(&formats, &page, table)?.len();
        Ok(None)
    });
    if let Err(e) = done {
        println!("!! {name}\tfailed: {e}");
    }
    moved
}

fn main() {
    let list = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut counts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for path in list.lines() {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !bytes.starts_with(b"PK") {
            continue;
        }
        let Ok(mut d) = Document::open(&bytes) else { continue };
        let was = lines(&d);
        if was.is_empty() {
            continue;
        }
        let name = path.rsplit('/').next().unwrap();
        let first = renew(&mut d, None, name);
        let again = renew(&mut d, None, name);
        if again > 0 {
            println!("!! {name}\tchanged {first} and then {again}");
        }
        let after = lines(&d);
        let tables = |d: &Document| -> Vec<Pos> {
            d.snapshot().body().fields().iter().filter(|f| f.name() == "TOC").map(|f| f.range.start).collect()
        };
        for n in 0..tables(&d).len() {
            let table = tables(&d).get(n).copied();
            renew(&mut d, table, name);
        }
        let saved = Document::open(&d.save().unwrap()).unwrap();
        let now = lines(&saved);
        let said = |l: &[(String, BTreeMap<&'static str, String>)]| l.iter().map(|l| l.0.clone()).collect::<Vec<_>>();
        if said(&now) != said(&after) {
            println!("!! {name}\tsays something else when all lines are new");
            let (a, b) = (said(&after), said(&now));
            a.iter().filter(|l| !b.contains(l)).take(4).for_each(|l| println!("  - {l:?}"));
            b.iter().filter(|l| !a.contains(l)).take(4).for_each(|l| println!("  + {l:?}"));
        }
        for (text, look) in &was {
            let Some((_, new)) = now.iter().find(|n| n.0 == *text) else { continue };
            for (k, v) in look {
                let c = counts.entry(k).or_default();
                if new[k] == *v {
                    c.0 += 1;
                } else {
                    c.1 += 1;
                    println!("{k}\t{name}\t{text}\n  - {v}\n  + {}", new[k]);
                }
            }
        }
    }
    for (k, (same, other)) in counts {
        eprintln!("{k}: {same} the same, {other} different");
    }
}
