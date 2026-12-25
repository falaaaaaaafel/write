//! Checks how words are spelled, in Indonesian and English.
//!
//! The words come from dictionaries that Hunspell and LibreOffice use. For Indonesian there are rules as well, because
//! no list has all that can be put before and behind a word there.
mod dictionary;
mod english;
mod fit;
mod indonesian;
mod suggest;
mod text;

use dictionary::Dictionary;
pub use fit::{Fit, Speaks};
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, PoisonError, RwLock},
};
pub use text::{Word, words};

/// A language that there is a dictionary for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Language {
    Indonesian,
    American,
    British,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::Indonesian, Language::American, Language::British];

    /// The language that a tag such as `en-US` is about. English of other countries goes by the British one, as
    /// most of them write it.
    pub fn of(tag: &str) -> Option<Language> {
        let mut parts = tag.split(['-', '_']);
        let name = parts.next()?.to_ascii_lowercase();
        let country = parts.next().map(str::to_ascii_uppercase);
        match name.as_str() {
            "id" | "in" => Some(Language::Indonesian),
            "en" => match country.as_deref() {
                None | Some("US" | "PH" | "PR" | "LR") => Some(Language::American),
                _ => Some(Language::British),
            },
            _ => None,
        }
    }

    /// Whether a language without a dictionary is so close to one that has it that they cannot be told apart by their
    /// words: Malay and Scots.
    pub fn is_near(tag: &str) -> bool {
        matches!(&*tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase(), "ms" | "sco")
    }

    /// The one that foreign words are most often in.
    fn other(self) -> Language {
        if self == Language::Indonesian { Language::American } else { Language::Indonesian }
    }

    fn dictionary(self) -> &'static Dictionary {
        static ALL: [LazyLock<Dictionary>; 3] = [
            LazyLock::new(|| Dictionary::read(Language::Indonesian)),
            LazyLock::new(|| Dictionary::read(Language::American)),
            LazyLock::new(|| Dictionary::read(Language::British)),
        ];
        &ALL[self as usize]
    }
}

/// A word that is wrong, or the part of it that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub word: Word,
    /// Right in itself, but said twice.
    pub again: bool,
}

/// Right when they are said twice.
const TWICE: [&str; 2] = ["had", "that"];

/// So many words in a row in another language are a quotation.
const QUOTED: usize = 4;

/// How many words to choose from at most.
const MOST: usize = 5;

/// How many answers are kept before it begins anew.
const KEPT: usize = 200_000;

/// The words that someone added.
#[derive(Default)]
struct Own {
    words: HashSet<String>,
    /// Each that was added or taken out, in turn.
    changes: Vec<String>,
}

/// Knows words: those in the dictionaries, and those that someone added.
#[derive(Default)]
pub struct Speller {
    own: RwLock<Own>,
    /// What the dictionaries said before.
    seen: RwLock<HashMap<(Language, Box<str>), bool>>,
}

impl Speller {
    /// Whether a word is right.
    pub fn knows(&self, language: Language, word: &str) -> bool {
        self.is_own(word) || self.listed(language, word)
    }

    fn listed(&self, language: Language, word: &str) -> bool {
        let key = (language, word.into());
        if let Some(known) = self.seen.read().unwrap_or_else(PoisonError::into_inner).get(&key) {
            return *known;
        }
        let known = language.dictionary().knows(word) || is_name(word);
        let mut seen = self.seen.write().unwrap_or_else(PoisonError::into_inner);
        if seen.len() >= KEPT {
            seen.clear();
        }
        seen.insert(key, known);
        known
    }

    /// Words that are wrong, or the parts of them that are, where hyphens hold them together. With `foreign`, words
    /// of another language are right where they are plainly meant to be that.
    pub fn check(&self, language: Language, words: &[Word], foreign: bool) -> Vec<Mistake> {
        let known: Vec<bool> = words.iter().map(|w| self.knows(language, &w.text)).collect();
        let foreign = if foreign { self.foreign(language, words, &known) } else { vec![false; words.len()] };
        let mut out = Vec::new();
        for (n, w) in words.iter().enumerate() {
            if w.again && !TWICE.contains(&w.text.as_str()) && !w.text.starts_with(char::is_uppercase) {
                out.push(Mistake { word: w.clone(), again: true });
            } else if !known[n] && !foreign[n] {
                out.extend(self.wrong_in(language, w).into_iter().map(|word| Mistake { word, again: false }));
            }
        }
        out
    }

    /// Which words are in another language and show it: a name, a word set apart, or one in a quotation.
    fn foreign(&self, language: Language, words: &[Word], known: &[bool]) -> Vec<bool> {
        let other = language.other();
        let mut out = vec![false; words.len()];
        let theirs = |n: usize| self.knows(other, &words[n].text);
        let mut n = 0;
        while n < words.len() {
            if known[n] {
                n += 1;
                continue;
            }
            let end = (n..words.len()).find(|i| !theirs(*i) || *i > n && words[*i].first).unwrap_or(words.len());
            let quoted = end - n >= QUOTED && known[n..end].iter().filter(|k| !**k).count() * 2 >= end - n;
            for i in n..end {
                let w = &words[i];
                let long = w.text.chars().count() > 2;
                out[i] = quoted || w.apart || long && !w.first && w.text.starts_with(char::is_uppercase);
            }
            n = end.max(n + 1);
        }
        out
    }

    /// The parts of a word that are wrong, or all of it.
    fn wrong_in(&self, language: Language, w: &Word) -> Vec<Word> {
        // With something in it that does not show, the parts cannot be told apart.
        if !w.text.contains('-') || w.text.chars().count() != w.to - w.from {
            return vec![w.clone()];
        }
        let mut out = Vec::new();
        let mut from = w.from;
        for part in w.text.split('-') {
            let to = from + part.chars().count();
            let known = language.dictionary().is_part(part)
                || part.chars().all(|c| !c.is_lowercase())
                || self.knows(language, part);
            if !known {
                out.push(Word { from, to, text: part.into(), ..w.clone() });
            }
            from = to + 1;
        }
        out
    }

    /// What may have been meant, the best first.
    pub fn suggest(&self, language: Language, word: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let own = self.own_words();
        let near = own.iter().filter(|o| suggest::is_near(&o.to_lowercase(), &word.to_lowercase()));
        for w in language.dictionary().suggest(word).into_iter().chain(near.cloned()) {
            if w != word && !out.contains(&w) {
                out.push(w);
            }
        }
        out.truncate(MOST);
        out
    }

    /// Adds a word to those that are right in every language.
    pub fn learn(&self, word: &str) {
        let mut own = self.own.write().unwrap_or_else(PoisonError::into_inner);
        if own.words.insert(word.into()) {
            own.changes.push(word.into());
        }
    }

    pub fn forget(&self, word: &str) {
        let mut own = self.own.write().unwrap_or_else(PoisonError::into_inner);
        if own.words.remove(word) {
            own.changes.push(word.into());
        }
    }

    /// How often words were added or taken out so far, for [`Self::changed_since`].
    pub fn version(&self) -> usize {
        self.own.read().unwrap_or_else(PoisonError::into_inner).changes.len()
    }

    /// The words that were added or taken out since then.
    pub fn changed_since(&self, version: usize) -> Vec<String> {
        self.own.read().unwrap_or_else(PoisonError::into_inner).changes[version..].to_vec()
    }

    /// The words that were added, in order.
    pub fn own_words(&self) -> Vec<String> {
        let own = self.own.read().unwrap_or_else(PoisonError::into_inner);
        let mut all: Vec<String> = own.words.iter().cloned().collect();
        all.sort_by_cached_key(|w| (w.to_lowercase(), w.clone()));
        all
    }

    fn is_own(&self, word: &str) -> bool {
        let own = &self.own.read().unwrap_or_else(PoisonError::into_inner).words;
        if own.is_empty() {
            return false;
        }
        let has = |w: &str| own.contains(w) || own.contains(&small(w));
        let ends = ["'s", "nya", "ku", "mu", "lah", "kah"];
        has(word) || ends.iter().filter_map(|e| word.strip_suffix(e)).any(|w| w.chars().count() > 2 && has(w))
    }
}

/// With a small letter first.
fn small(word: &str) -> String {
    let mut rest = word.chars();
    rest.next().map_or(String::new(), |c| c.to_lowercase().chain(rest).collect())
}

/// With a capital first.
fn capital(word: &str) -> String {
    let mut rest = word.chars();
    rest.next().map_or(String::new(), |c| c.to_uppercase().chain(rest).collect())
}

/// Whether a dictionary has a word only with a capital. Such names are the same in any language.
fn is_name(word: &str) -> bool {
    let has = |l: Language| {
        let d = l.dictionary();
        d.knows(word) && !d.knows(&small(word))
    };
    word.starts_with(char::is_uppercase) && (has(Language::American) || has(Language::Indonesian))
}
