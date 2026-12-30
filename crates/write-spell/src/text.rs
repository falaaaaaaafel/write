//! Which words there are in a text.

/// A word, and where it is in the text, counted in characters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Word {
    pub from: usize,
    pub to: usize,
    /// As it is written, with plain apostrophes and hyphens.
    pub text: String,
    /// Whether a sentence begins with it, so that a capital says nothing.
    pub first: bool,
    /// Whether the word before it is the same, with nothing but spaces between.
    pub again: bool,
    /// Set in another way than the text around it, as foreign words are. That is for the caller to say.
    pub apart: bool,
}

/// What is not said when a line does not end there.
const SOFT_HYPHEN: char = '\u{AD}';

/// The words of a text that can be looked up. Addresses, abbreviations with full stops, and what has figures in it
/// are none, nor are words all in capitals: those are names of things more often than words.
pub fn words(text: &str) -> Vec<Word> {
    let all: Vec<char> = text.chars().map(plain).collect();
    let mut out: Vec<Word> = Vec::new();
    let mut at = 0;
    while at < all.len() {
        if all[at].is_whitespace() {
            at += 1;
            continue;
        }
        let end = all[at..].iter().position(|c| c.is_whitespace()).map_or(all.len(), |n| at + n);
        if !is_sign(&all[at..end]) {
            in_chunk(&all, at, end, &mut out);
        }
        at = end;
    }
    for n in 1..out.len() {
        let (a, b) = (&out[n - 1], &out[n]);
        out[n].again =
            a.text.to_lowercase() == b.text.to_lowercase() && all[a.to..b.from].iter().all(|c| c.is_whitespace());
    }
    out
}

fn plain(c: char) -> char {
    match c {
        '‘' | '’' | 'ʼ' => '\'',
        '\u{2010}' | '\u{2011}' => '-',
        _ => c,
    }
}

/// Whether something between spaces is an address, a name in a program, or an abbreviation.
fn is_sign(chunk: &[char]) -> bool {
    let ends = |c: &char| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '~');
    let from = chunk.iter().position(|c| !ends(c)).unwrap_or(0);
    let to = chunk.iter().rposition(|c| !ends(c)).map_or(0, |n| n + 1);
    if from >= to {
        return true;
    }
    let s: String = chunk[from..to].iter().collect();
    if s.contains("://") || s.contains(['@', '_', '\\']) || s.starts_with("www.") || s.starts_with("~/") {
        return true;
    }
    if s.starts_with('/') && s[1..].contains('/') {
        return true;
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    // `S.Pd`, `a.n`, `Ph.D`.
    if parts.iter().all(|p| p.chars().count() <= 3) {
        return true;
    }
    // `example.com/page`, `notes.txt`.
    let host = s.split(['/', '?', '#', ':']).next().unwrap_or("");
    let last = host.rsplit('.').next().unwrap_or("");
    host.contains('.')
        && host.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'))
        && (2..=4).contains(&last.len())
}

fn in_chunk(all: &[char], mut at: usize, end: usize, out: &mut Vec<Word>) {
    let inner = |i: usize| {
        let beside = |j: Option<usize>| j.is_some_and(|j| j < end && all[j].is_alphanumeric());
        matches!(all[i], '\'' | '-') && beside(i.checked_sub(1)) && beside(Some(i + 1))
    };
    let part = |i: usize| all[i].is_alphanumeric() || is_mark(all[i]) || all[i] == SOFT_HYPHEN || inner(i);
    while at < end {
        if !part(at) {
            at += 1;
            continue;
        }
        let to = (at..end).find(|i| !part(*i)).unwrap_or(end);
        let text: String = all[at..to].iter().filter(|c| **c != SOFT_HYPHEN).collect();
        if can_be_looked_up(&text) {
            out.push(Word { from: at, to, text, first: begins_sentence(&all[..at]), ..Word::default() });
        }
        at = to;
    }
}

/// Whether what stands before a word is the end of a sentence, or nothing.
fn begins_sentence(before: &[char]) -> bool {
    let last =
        before.iter().rev().find(|c| !c.is_whitespace() && !matches!(c, '"' | '“' | '”' | '\'' | '(' | '[' | '«'));
    last.is_none_or(|c| matches!(c, '.' | '!' | '?' | ':' | '…' | '•' | '–' | '—'))
}

/// An accent that stands by itself.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}')
}

fn can_be_looked_up(word: &str) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic());
    letters.clone().count() > 1
        && word.chars().all(|c| !c.is_numeric() && (!c.is_alphabetic() || is_latin(c)))
        && !in_capitals(word)
        && !word.chars().any(is_scholarly)
}

/// The letters, and the accents that stand by themselves, that Arabic words are written with in Latin script. All that
/// the dictionaries have of them are a few names from other countries.
fn is_scholarly(c: char) -> bool {
    matches!(c, '\u{304}' | '\u{323}' | '\u{32E}' | '\u{331}') || "āīūḥṣḍṭẓṡżṯḏḫǧġšĀĪŪḤṢḌṬẒṠŻṮḎḪǦĠŠ".contains(c)
}

fn is_latin(c: char) -> bool {
    matches!(c, 'A'..='Z' | 'a'..='z' | 'ª' | 'º' | 'À'..='ʯ' | 'Ḁ'..='ỿ' | 'ﬀ'..='ﬆ')
}

/// `NATO`, and `CPUs`.
fn in_capitals(word: &str) -> bool {
    let word = word.strip_suffix("'s").or(word.strip_suffix('s')).unwrap_or(word);
    let mut letters = word.chars().filter(|c| c.is_alphabetic());
    letters.clone().count() > 1 && letters.all(char::is_uppercase)
}
