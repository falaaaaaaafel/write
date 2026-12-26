//! Opens every `.docx` below a folder, saves it twice and compares the content.
//!
//! `roundtrip <folder> [take every nth file] [list of files that may fail]`. The plain save must keep
//! every part byte for byte. The rewritten save must say the same in every part, read by code that shares
//! nothing with the code under test except the XML parser.
//!
//! The list has the end of a path on each line. Any other file that fails makes the program fail.
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};
use write_doc::{
    Document, Error,
    package::Package,
    xml::{El, Node, parse_part},
};

const WRAPS: [&str; 11] = [
    "w:hyperlink",
    "w:ins",
    "w:del",
    "w:moveFrom",
    "w:moveTo",
    "w:smartTag",
    "w:customXml",
    "w:fldSimple",
    "w:dir",
    "w:bdo",
    "w:sdt",
];

/// Whether the space around text counts. The root of a part can say so for all of it.
fn spaced(e: &El) -> bool {
    e.attr("xml:space") == Some("preserve")
}

/// Everything an element says, one line per fact, without what may legitimately differ.
fn facts(e: &El, spaced: bool, out: &mut Vec<String>) {
    if e.name == "w:p" {
        out.push(format!("<w:p{:?}", e.attrs));
        if let Some(p) = e.get("w:pPr") {
            out.push(sorted(p));
        }
        inline(e, spaced, out);
        return out.push("/w:p".into());
    }
    if e.name.ends_with("Pr") && e.name != "w:sdtPr" {
        return out.push(sorted(e));
    }
    // That a text was proofread is not said of one that was written anew.
    if e.name == "w:proofState" {
        return;
    }
    out.push(format!("<{}{:?}", e.name, e.attrs));
    for k in &e.kids {
        match k {
            Node::El(k) => facts(k, spaced, out),
            Node::Text(t) if t.trim().is_empty() => {}
            Node::Text(t) => out.push(t.clone()),
        }
    }
    out.push(format!("/{}", e.name));
}

/// Property elements may come in any order.
fn sorted(e: &El) -> String {
    let mut v: Vec<String> = e.els().map(El::to_string).collect();
    v.sort();
    if v.is_empty() { String::new() } else { format!("{}{v:?}", e.name) }
}

fn inline(p: &El, spaced: bool, out: &mut Vec<String>) {
    for e in p.els() {
        match e.name.as_str() {
            "w:pPr" | "w:proofErr" | "w:lastRenderedPageBreak" => {}
            "w:r" => {
                let f = e.get("w:rPr").map(sorted).unwrap_or_default();
                for k in e.els() {
                    match k.name.as_str() {
                        "w:rPr" | "w:lastRenderedPageBreak" | "w:proofErr" => {}
                        n @ ("w:t" | "w:delText") => {
                            let t = k.text().replace(['\t', '\n', '\r'], " ");
                            let t = if spaced || self::spaced(k) { &t } else { t.trim_matches(' ') };
                            out.extend(t.chars().map(|c| format!("{n} {c} {f}")));
                        }
                        _ => out.push(format!("{} {f}", whole(k, spaced))),
                    }
                }
            }
            n if WRAPS.contains(&n) => {
                out.push(format!("<{n}{:?}", e.attrs));
                match e.get("w:sdtContent") {
                    Some(c) => {
                        e.els().filter(|k| k.name != "w:sdtContent").for_each(|k| out.push(k.to_string()));
                        inline(c, spaced, out);
                    }
                    None => inline(e, spaced, out),
                }
                out.push(format!("/{n}"));
            }
            _ => out.push(whole(e, spaced)),
        }
    }
}

/// An object as it is. Text in it may say for itself what the part says for all of it.
fn whole(e: &El, spaced: bool) -> String {
    let xml = e.to_string();
    if spaced { xml.replace(" xml:space=\"preserve\"", "") } else { xml }
}

fn check(path: &Path) -> Result<bool, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let doc = match Document::open(&bytes) {
        Ok(d) => d,
        Err(Error::NotDocx | Error::OldDoc | Error::Protected) => return Ok(false),
        Err(e) => return Err(format!("open: {e}")),
    };
    let before = Package::read(&bytes).map_err(|e| e.to_string())?;
    let read = |b: write_doc::Result<Vec<u8>>| b.and_then(|b| Package::read(&b)).map_err(|e| format!("save: {e}"));
    let (plain, anew) = (read(doc.save())?, read(doc.save_rewritten())?);
    for n in before.names() {
        if plain.get(n) != before.get(n) {
            return Err(format!("plain save changed {n}"));
        }
        let (a, b) = (before.get(n).expect("listed"), anew.get(n).ok_or_else(|| format!("{n} is missing"))?);
        if a == b {
            continue;
        }
        let parse = |b: &[u8]| parse_part(b).map_err(|e| format!("{n}: {e}"));
        let (mut x, mut y) = (Vec::new(), Vec::new());
        let (was, mut now) = (parse(a)?.root, parse(b)?.root);
        // A name declared further in can move to the top.
        now.attrs.retain(|(k, _)| !k.starts_with("xmlns:") || was.attr(k).is_some());
        facts(&was, spaced(&was), &mut x);
        facts(&now, spaced(&now), &mut y);
        x.retain(|f| !f.is_empty());
        y.retain(|f| !f.is_empty());
        if x != y {
            let i = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
            let show = |v: &[String]| v.get(i).map_or("(end)".into(), |s| s.chars().take(160).collect::<String>());
            return Err(format!("{n} fact {i}: was {} now {}", show(&x), show(&y)));
        }
    }
    Ok(true)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("docx") || x.eq_ignore_ascii_case("docm")) {
            out.push(p);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut files = Vec::new();
    collect(Path::new(&args[1]), &mut files);
    files.sort();
    let files: Vec<_> = files.into_iter().step_by(args.get(2).map_or(1, |n| n.parse().expect("a number"))).collect();
    let (next, good, skipped, bad) =
        (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(Vec::new()));
    let started = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match std::panic::catch_unwind(|| check(f)).unwrap_or_else(|_| Err("panic".into())) {
                        Ok(true) => drop(good.fetch_add(1, Ordering::Relaxed)),
                        Ok(false) => {
                            skipped.fetch_add(1, Ordering::Relaxed);
                            if std::env::var_os("LIST_SKIPPED").is_some() {
                                println!("skipped {}", f.display());
                            }
                        }
                        Err(e) => bad.lock().expect("not poisoned").push((f.clone(), e)),
                    }
                }
            });
        }
    });
    let known = args.get(3).map(|l| std::fs::read_to_string(l).expect("a list of files")).unwrap_or_default();
    let known: Vec<&str> = known.lines().filter(|l| !l.is_empty()).collect();
    let (known, bad): (Vec<_>, Vec<_>) =
        bad.into_inner().expect("not poisoned").into_iter().partition(|(f, _)| known.iter().any(|k| f.ends_with(k)));
    for (f, e) in bad.iter().take(60) {
        println!("{}\n    {e}", f.display());
    }
    println!(
        "{} files in {:.0?}: {} lossless, {} not lossless, {} that may fail, {} not Word documents",
        files.len(),
        started.elapsed(),
        good.into_inner(),
        bad.len(),
        known.len(),
        skipped.into_inner()
    );
    if !bad.is_empty() {
        std::process::exit(1);
    }
}
