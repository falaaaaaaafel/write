//! The dictionaries that come with Write.
use crate::{Language, capital, english, indonesian, small, suggest};
use std::collections::{HashMap, HashSet};

/// Parts that stand before a hyphen without being words.
const BEFORE_HYPHEN: [&str; 47] = [
    "ad", "al", "an", "anti", "ar", "as", "ash", "at", "az", "bi", "co", "counter", "de", "di", "eco", "el", "ex",
    "extra", "hyper", "inter", "intra", "ke", "macro", "mega", "meta", "micro", "mid", "mini", "multi", "neo", "non",
    "pasca", "poly", "post", "pra", "pre", "pro", "pseudo", "quasi", "re", "se", "semi", "socio", "sub", "super",
    "trans", "ultra",
];

/// Names that would be a mistake with a small letter.
const NAMES: [&str; 6] = ["Indera", "Karna", "Putera", "Puteri", "Rizki", "Samudera"];

pub(crate) struct Dictionary {
    language: Language,
    pub(crate) words: spellbook::Dictionary,
    /// For Indonesian: words that are listed themselves and not made by a rule.
    pub(crate) listed: HashSet<Box<str>>,
    /// Words that are used a lot, and how many are used more.
    pub(crate) common: HashMap<Box<str>, usize>,
    /// Words that many write in a way that is not the standard one, and what that is.
    pub(crate) wrong: HashMap<&'static str, &'static str>,
}

fn lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines().filter(|l| !l.is_empty())
}

fn in_order(words: impl Iterator<Item = &'static str>) -> HashMap<Box<str>, usize> {
    let mut out = HashMap::new();
    for (w, n) in words.zip(0..) {
        out.entry(w.into()).or_insert(n);
    }
    out
}

impl Dictionary {
    pub(crate) fn read(language: Language) -> Dictionary {
        let (rules, list) = match language {
            Language::Indonesian => (include_str!("../words/id.aff"), include_str!("../words/id.dic")),
            Language::American => (include_str!("../words/en-US.aff"), include_str!("../words/en-US.dic")),
            Language::British => (include_str!("../words/en-GB.aff"), include_str!("../words/en-GB.dic")),
        };
        let words = spellbook::Dictionary::new(rules, list).expect("the dictionaries are read in the tests");
        let mut out =
            Dictionary { language, words, listed: HashSet::new(), common: HashMap::new(), wrong: HashMap::new() };
        if language == Language::Indonesian {
            out.add_indonesian(list);
        } else {
            out.add(lines(include_str!("../words/en-more.txt")));
            out.common = in_order(lines(include_str!("../words/en-common.txt")));
        }
        out
    }

    fn add(&mut self, words: impl Iterator<Item = &'static str>) {
        for w in words {
            // It says no only to flags that are not there.
            let _ = self.words.add(w);
        }
    }

    fn add_indonesian(&mut self, list: &str) {
        self.wrong = lines(include_str!("../words/id-wrong.txt")).filter_map(|l| l.split_once(' ')).collect();
        for w in self.wrong.keys() {
            self.words.remove_stem(w);
        }
        let own = list.lines().skip(1).map(|l| l.split('/').next().unwrap_or("").trim());
        self.listed = own.filter(|w| !self.wrong.contains_key(w)).map(Box::from).collect();
        let more = || lines(include_str!("../words/id-more.txt"));
        self.add(more().chain(lines(include_str!("../words/id-names.txt"))));
        self.listed.extend(more().map(Box::from));
        self.common = in_order(lines(include_str!("../words/id-common.txt")).chain(more()));
    }

    pub(crate) fn knows(&self, word: &str) -> bool {
        if self.language == Language::Indonesian {
            if NAMES.contains(&word) {
                return true;
            }
            if indonesian::is_wrong(self, &word.to_lowercase()) {
                return false;
            }
        }
        self.words.check(word)
            || match self.language {
                Language::Indonesian => {
                    let small = small(word);
                    !small.contains(char::is_uppercase) && indonesian::accepts(self, &small)
                }
                Language::British => {
                    Language::American.dictionary().words.check(word)
                        && !english::is_american(word, |w| self.words.check(w))
                }
                Language::American => {
                    Language::British.dictionary().words.check(word)
                        && !english::is_british(word, |w| self.words.check(w))
                }
            }
    }

    /// Whether something can stand before a hyphen without being a word.
    pub(crate) fn is_part(&self, part: &str) -> bool {
        part.chars().count() < 2 || BEFORE_HYPHEN.contains(&small(part).as_str())
    }

    pub(crate) fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        if word.starts_with(char::is_lowercase) && self.words.check(&capital(word)) {
            out.push(capital(word));
        }
        match self.language {
            Language::Indonesian => out.extend(suggest::indonesian(self, word)),
            _ => out.extend(suggest::english(self, word)),
        }
        out
    }
}
