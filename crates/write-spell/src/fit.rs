//! What language a text is in, by how many of its words are known.
use crate::{Language, Speller, Word};
use std::ops::Add;

/// So many words, with so many letters in all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    words: usize,
    letters: usize,
}

/// How much of a text is in each language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    all: Count,
    indonesian: Count,
    english: Count,
}

/// What a text is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaks {
    This(Language),
    /// One that there is no dictionary for.
    Another,
    /// It is too short to say.
    TooLittle,
}

/// So many words are needed to say anything.
const ENOUGH: usize = 5;
/// So many, to say that it is none of the languages that are known.
const ENOUGH_FOR_NONE: usize = 8;

/// Short words are words in other languages too, by chance. So many letters are not.
const CHANCE: usize = 5;

/// Words that English takes along in names and phrases, and that say more of other languages.
const TAKEN: [&str; 12] = ["da", "de", "del", "der", "en", "est", "et", "la", "le", "les", "van", "von"];

impl Speller {
    /// Names say nothing of the language that a text is in, so only words with a small letter are counted, and the
    /// first of a sentence.
    pub fn fit(&self, words: &[Word]) -> Fit {
        let telling = words.iter().filter(|w| w.first || w.text.starts_with(char::is_lowercase));
        let english = |w: &str| !TAKEN.contains(&w) && self.knows(Language::American, w);
        telling.fold(Fit::default(), |f, w| {
            let one = Count { words: 1, letters: w.text.chars().count() };
            let count = |c: Count, is: bool| if is { c + one } else { c };
            Fit {
                all: f.all + one,
                indonesian: count(f.indonesian, self.knows(Language::Indonesian, &w.text)),
                english: count(f.english, english(&w.text)),
            }
        })
    }
}

impl Fit {
    /// What there is of a language, what there is of the other one, and which that is.
    fn sides(self, language: Language) -> (Count, Count, Language) {
        match language {
            Language::Indonesian => (self.indonesian, self.english, Language::American),
            _ => (self.english, self.indonesian, Language::Indonesian),
        }
    }

    /// The language of a text that says it is in `tagged`, or in one that there is no dictionary for.
    pub fn language(self, tagged: Option<Language>) -> Speaks {
        let all = self.all.words;
        if all < ENOUGH {
            return Speaks::TooLittle;
        }
        let Some(tagged) = tagged else {
            // Nearly all of it has to be known to say that it is not what it says.
            let (own, other, instead) = self.sides(Language::American);
            let best = if other.words > own.words { instead } else { Language::American };
            return if own.words.max(other.words) * 4 >= all * 3 { Speaks::This(best) } else { Speaks::Another };
        };
        let (own, other, instead) = self.sides(tagged);
        if all >= ENOUGH_FOR_NONE && own.words.max(other.words) * 5 < all * 2 {
            return Speaks::Another;
        }
        // Another has to know a good part more to be taken instead.
        if other.words >= own.words + 2.max(all / 5) { Speaks::This(instead) } else { Speaks::This(tagged) }
    }

    /// The language of a text that is too short to be sure of, such as a heading, in a document in `usual`.
    pub fn leaning(self, usual: Language) -> Language {
        let (own, other, instead) = self.sides(usual);
        if other.letters >= own.letters + CHANCE { instead } else { usual }
    }
}

impl Add for Count {
    type Output = Count;

    fn add(self, b: Count) -> Count {
        Count { words: self.words + b.words, letters: self.letters + b.letters }
    }
}

impl Add for Fit {
    type Output = Fit;

    fn add(self, b: Fit) -> Fit {
        Fit { all: self.all + b.all, indonesian: self.indonesian + b.indonesian, english: self.english + b.english }
    }
}
