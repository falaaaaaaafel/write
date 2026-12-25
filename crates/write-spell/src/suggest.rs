//! What may have been meant by a word that is wrong.
use crate::{capital, dictionary::Dictionary, indonesian, small};

/// A word that is one slip away, and how unlikely it is that this was meant.
type Guess = (f32, String);

/// A guess that is no worse than this is a word that is used a lot.
const LIKELY: f32 = 9.5;
/// How often words that are not in the list of common ones are used, as a place in that list.
const RARE: usize = 30_000;

/// What the rules of the dictionary make of it.
fn by_rules(d: &Dictionary, word: &str) -> Vec<String> {
    let mut out = Vec::new();
    d.words.suggest(word, &mut out);
    let odd = |w: &str| {
        // `t eh`, and capitals that were not there.
        let split = w.split([' ', '-']).any(|p| p.chars().count() < 2 && !matches!(p, "a" | "I"));
        let capitals = |w: &str| w.chars().skip(1).filter(|c| c.is_uppercase()).count();
        split || capitals(w) > capitals(word)
    };
    out.retain(|w| !odd(w) && w.split(' ').all(|p| d.knows(p)));
    out
}

/// Two words that are often written as one, though a word that is one slip away is used more.
const APART: [(&str, &str); 8] = [
    ("alot", "a lot"),
    ("aswell", "as well"),
    ("atleast", "at least"),
    ("eachother", "each other"),
    ("incase", "in case"),
    ("infact", "in fact"),
    ("infront", "in front"),
    ("noone", "no one"),
];

pub(crate) fn english(d: &Dictionary, word: &str) -> Vec<String> {
    let low = small(word);
    if !low.is_ascii() || low.contains(char::is_uppercase) {
        return by_rules(d, word);
    }
    // `dont`.
    let marked = (1..low.len()).map(|n| format!("{}'{}", &low[..n], &low[n..]));
    let mut out: Vec<String> = marked.filter(|w| !w.ends_with("'s") && d.words.check(w)).collect();
    out.extend(APART.iter().filter(|(w, _)| *w == low).map(|(_, two)| two.to_string()));
    likely_first(&mut out, near(d, &low), two(d, &low, |a| a.len() > 2 || a == "a"));
    out.extend(by_rules(d, &low));
    like(word, out)
}

pub(crate) fn indonesian(d: &Dictionary, word: &str) -> Vec<String> {
    let low = small(word);
    if !low.is_ascii() || low.contains(char::is_uppercase) {
        return by_rules(d, word);
    }
    let mut out = Vec::new();
    if let Some(w) = d.wrong.get(low.as_str()) {
        out.push(w.to_string());
    }
    // The longest first, so that `himbauan` goes before `himbau`.
    let mut inside: Vec<_> = d.wrong.iter().filter(|(w, _)| w.len() > 3 && low.contains(**w)).collect();
    inside.sort_by_key(|(w, _)| (std::cmp::Reverse(w.len()), **w));
    out.extend(inside.into_iter().map(|(a, b)| low.replacen(a, b, 1)).filter(|w| w.split(' ').all(|w| d.knows(w))));
    out.extend(indonesian::apart_from_place(&low));
    out.extend(indonesian::with_nasal(&low).filter(|w| d.knows(w)));
    likely_first(&mut out, near(d, &low), two(d, &low, |a| a.len() > 2 || matches!(a, "di" | "ke")));
    if out.len() < 2 {
        out.extend(by_rules(d, &low));
    }
    like(word, out)
}

/// With a capital, if the word has one.
fn like(word: &str, mut all: Vec<String>) -> Vec<String> {
    if word.starts_with(char::is_uppercase) {
        all.iter_mut().for_each(|w| *w = capital(w));
    }
    all
}

/// The words that are used a lot, then two words without a space, and then the others.
fn likely_first(out: &mut Vec<String>, mut near: Vec<Guess>, two: Option<String>) {
    let rest = near.split_off(near.partition_point(|(cost, _)| *cost < LIKELY));
    out.extend(near.into_iter().map(|g| g.1));
    out.extend(two);
    out.extend(rest.into_iter().map(|g| g.1));
}

/// The words that are one slip away, the most likely first.
fn near(d: &Dictionary, low: &str) -> Vec<Guess> {
    let mut near: Vec<Guess> = one_away(low).into_iter().filter(|(_, w)| d.knows(w)).collect();
    for (cost, w) in &mut near {
        *cost += (d.common.get(w.as_str()).copied().unwrap_or(RARE) as f32 + 50.0).ln();
        // The first letter is seldom the wrong one.
        *cost += if w.as_bytes()[0] != low.as_bytes()[0] { 1.5 } else { 0.0 };
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near
}

/// Two words that nothing was put between, if both are used a lot. `starts` says what the first can be.
fn two(d: &Dictionary, low: &str, starts: impl Fn(&str) -> bool) -> Option<String> {
    let rank = |w: &str| d.common.get(w).copied();
    let parts = (1..low.len().saturating_sub(1)).map(|n| low.split_at(n));
    let all = parts.filter(|(a, b)| starts(a) && b.len() > 2);
    all.filter_map(|(a, b)| Some((rank(a).or((a.len() == 1).then_some(0))?.max(rank(b)?), a, b)))
        .min()
        .map(|(_, a, b)| format!("{a} {b}"))
}

/// Every word that one slip of the keys would make this one of, with how unlikely the slip is.
fn one_away(word: &str) -> Vec<Guess> {
    let mut out = Vec::new();
    for n in 0..=word.len() {
        let (a, b) = word.split_at(n);
        for c in 'a'..='z' {
            out.push((0.3, format!("{a}{c}{b}")));
        }
        let Some(first) = b.chars().next() else { continue };
        out.push((0.7, format!("{a}{}", &b[1..])));
        if let Some(second) = b[1..].chars().next().filter(|c| *c != first) {
            out.push((0.0, format!("{a}{second}{first}{}", &b[2..])));
        }
        for c in ('a'..='z').filter(|c| *c != first) {
            out.push((if are_beside(c, first) { 0.6 } else { 1.0 }, format!("{a}{c}{}", &b[1..])));
        }
    }
    out
}

/// Whether two letters are next to each other on a keyboard.
fn are_beside(a: char, b: char) -> bool {
    let place = |c: char| {
        ["qwertyuiop", "asdfghjkl", "zxcvbnm"].iter().zip(0i32..).find_map(|(r, y)| Some((r.find(c)? as i32, y)))
    };
    place(a).zip(place(b)).is_some_and(|((x, y), (z, w))| (x - z).abs() <= 1 && (y - w).abs() <= 1)
}

/// Whether two words differ by one letter or two that changed places.
pub(crate) fn is_near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    if a.is_empty() || b.is_empty() {
        return a.len() + b.len() == 1;
    }
    a[1..] == b[1..]
        || a[1..] == *b
        || *a == b[1..]
        || a.len() > 1 && b.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]
}
