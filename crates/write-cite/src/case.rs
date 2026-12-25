//! Capital and small letters.
use crate::tok::{Look, Tok, Toks, Wrap};

#[derive(Clone, Copy, PartialEq)]
enum To {
    Same,
    Upper,
    Lower,
}

/// A letter, and whether its case may change.
struct Letter {
    c: char,
    free: bool,
    to: To,
}

const SMALL: &[&str] = &[
    "a",
    "about",
    "according",
    "across",
    "afore",
    "after",
    "against",
    "ahead",
    "along",
    "alongside",
    "amid",
    "amidst",
    "among",
    "amongst",
    "an",
    "and",
    "anenst",
    "apart",
    "apropos",
    "apud",
    "around",
    "as",
    "aside",
    "astride",
    "at",
    "athwart",
    "atop",
    "back",
    "barring",
    "because",
    "before",
    "behind",
    "below",
    "beneath",
    "beside",
    "besides",
    "between",
    "beyond",
    "but",
    "by",
    "c",
    "ca",
    "circa",
    "close",
    "d'",
    "d’",
    "de",
    "despite",
    "down",
    "due",
    "during",
    "et",
    "except",
    "far",
    "for",
    "forenenst",
    "from",
    "given",
    "in",
    "inside",
    "instead",
    "into",
    "lest",
    "like",
    "modulo",
    "near",
    "next",
    "nor",
    "notwithstanding",
    "of",
    "off",
    "on",
    "onto",
    "or",
    "out",
    "outside",
    "over",
    "per",
    "plus",
    "prior",
    "pro",
    "pursuant",
    "qua",
    "rather",
    "regardless",
    "sans",
    "since",
    "so",
    "such",
    "than",
    "that",
    "the",
    "through",
    "throughout",
    "thru",
    "thruout",
    "till",
    "to",
    "toward",
    "towards",
    "under",
    "underneath",
    "until",
    "unto",
    "up",
    "upon",
    "v.",
    "van",
    "versus",
    "via",
    "vis-à-vis",
    "von",
    "vs.",
    "whereas",
    "with",
    "within",
    "without",
    "yet",
];

/// Those that are small only together with the next word.
const PAIRS: &[(&str, &str)] = &[
    ("according", "to"),
    ("ahead", "of"),
    ("apart", "from"),
    ("back", "to"),
    ("because", "of"),
    ("close", "to"),
    ("due", "to"),
    ("far", "from"),
    ("instead", "of"),
    ("outside", "of"),
    ("prior", "to"),
    ("pursuant", "to"),
    ("rather", "than"),
    ("regardless", "of"),
    ("such", "as"),
    ("that", "of"),
];

fn letters(t: &Toks) -> Vec<Letter> {
    let mut out = Vec::new();
    let mut held: Vec<bool> = Vec::new();
    for t in &t.0 {
        match t {
            Tok::Open(w) => held.push(matches!(
                w,
                Wrap::AsIs | Wrap::Look(Look::Plain) | Wrap::Mark(Look::Raised | Look::Lowered | Look::SmallCaps(_))
            )),
            Tok::Close => _ = held.pop(),
            Tok::Text(s) => {
                let free = !held.contains(&true);
                out.extend(s.chars().map(|c| Letter { c, free, to: To::Same }));
            }
        }
    }
    out
}

fn put_back(t: Toks, letters: &[Letter], language: &str) -> Toks {
    let turkish = language.starts_with("tr") || language.starts_with("az");
    let mut all = letters.iter();
    let turn = |s: String| {
        let mut out = String::with_capacity(s.len());
        for l in all.by_ref().take(s.chars().count()) {
            match (l.to, l.free) {
                (To::Same, _) | (_, false) => out.push(l.c),
                (To::Upper, _) if turkish && l.c == 'i' => out.push('İ'),
                (To::Lower, _) if turkish && l.c == 'I' => out.push('ı'),
                (To::Upper, _) => out.extend(l.c.to_uppercase()),
                (To::Lower, _) => out.extend(l.c.to_lowercase()),
            }
        }
        out
    };
    let mut turn = turn;
    Toks(t.0.into_iter().map(|t| if let Tok::Text(s) = t { Tok::Text(turn(s)) } else { t }).collect())
}

/// Where the words are. A hyphen, a dash or a slash ends one too.
fn words(all: &[Letter]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut from = None;
    for (n, l) in all.iter().enumerate() {
        let gap = l.c.is_whitespace() || "-–—/‐‑".contains(l.c);
        match (gap, from) {
            (false, None) => from = Some(n),
            (true, Some(f)) => {
                out.push(f..n);
                from = None;
            }
            _ => {}
        }
    }
    out.extend(from.map(|f| f..all.len()));
    out
}

/// The word without the signs around it.
fn core(all: &[Letter], word: &std::ops::Range<usize>) -> std::ops::Range<usize> {
    let sign = |n: &usize| !all[*n].c.is_alphanumeric();
    let from = word.clone().find(|n| !sign(n)).unwrap_or(word.end);
    let to = word.clone().rev().find(|n| !sign(n)).map_or(from, |n| n + 1);
    from..to.max(from)
}

fn all_capitals(all: &[Letter]) -> bool {
    let mut free = all.iter().filter(|l| l.free && l.c.is_alphabetic()).peekable();
    free.peek().is_some() && free.all(|l| !l.c.is_lowercase())
}

/// Makes the first letter of a word a capital, when the word has none.
fn raise(all: &mut [Letter], word: std::ops::Range<usize>) {
    if all[word.clone()].iter().any(|l| l.c.is_uppercase()) {
        return;
    }
    if let Some(l) = all[word].iter_mut().find(|l| l.c.is_alphanumeric()) {
        // A Greek letter by itself is a sign.
        if !('α'..='ω').contains(&l.c) {
            l.to = To::Upper;
        }
    }
}

/// Writes text in this case, one of those that `text-case` can have.
pub(crate) fn turn(t: Toks, case: &str, language: &str, english: bool) -> Toks {
    let mut all = letters(&t);
    match case {
        "lowercase" => all.iter_mut().for_each(|l| l.to = To::Lower),
        "uppercase" => all.iter_mut().for_each(|l| l.to = To::Upper),
        "capitalize-first" => {
            if let Some(w) = words(&all).into_iter().find(|w| !core(&all, w).is_empty()) {
                let c = core(&all, &w);
                raise(&mut all, c);
            }
        }
        "capitalize-all" => {
            for w in words(&all) {
                let c = core(&all, &w);
                raise(&mut all, c);
            }
        }
        "sentence" => {
            if all_capitals(&all) {
                let first = all.iter().position(|l| l.c.is_alphabetic());
                all.iter_mut().skip(first.map_or(0, |f| f + 1)).for_each(|l| l.to = To::Lower);
            } else {
                // Words that have a capital only in front lose it.
                for (n, w) in words(&all).into_iter().enumerate() {
                    let c = core(&all, &w);
                    if n == 0 {
                        raise(&mut all, c);
                    } else if c.len() > 1 && all[c.start + 1..c.end].iter().all(|l| !l.c.is_uppercase()) {
                        all[c.start].to = To::Lower;
                    }
                }
            }
        }
        "title" if english => title(&mut all),
        _ => return t,
    }
    put_back(t, &all, language)
}

fn title(all: &mut [Letter]) {
    let list = words(all);
    let said: Vec<String> =
        list.iter().map(|w| all[w.clone()].iter().map(|l| l.c).collect::<String>().to_lowercase()).collect();
    let real: Vec<usize> = (0..list.len()).filter(|n| !core(all, &list[*n]).is_empty()).collect();
    let mut fresh = true;
    for (n, w) in list.iter().enumerate() {
        let c = core(all, w);
        if c.is_empty() {
            fresh |= said[n].contains([':', '?', '!']);
            continue;
        }
        let bare: String = all[c.clone()].iter().map(|l| l.c).collect::<String>().to_lowercase();
        let hyphen = |at: Option<usize>| at.and_then(|a| all.get(a)).is_some_and(|l| "-‐‑".contains(l.c));
        let (joined, joins) = (hyphen(w.start.checked_sub(1)), hyphen(Some(w.end)));
        let dotted = said[n].trim_end_matches([',', ';', ':']);
        let mut small = SMALL.contains(&bare.as_str()) || SMALL.contains(&dotted);
        if let Some((_, next)) = PAIRS.iter().find(|(a, _)| *a == bare) {
            small = said.get(n + 1).is_some_and(|s| s.starts_with(next));
        }
        let last = real.last() == Some(&n);
        let capitals = all[c.clone()].iter().filter(|l| l.c.is_uppercase() && l.to != To::Lower).count();
        let long = c.len();
        if small && !fresh && !last && !(joins && !joined) {
            // One that is written in capitals has a reason, but not when it only begins with one.
            if capitals == 0 {
                all[c].iter_mut().for_each(|l| l.to = To::Lower);
            }
        } else if capitals == 0 && !(joined && long == 1) {
            raise(all, c);
        }
        fresh = said[n].ends_with([':', '?', '!']) || (said[n].ends_with('.') && long > 2 && !small);
    }
}
