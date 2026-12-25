//! What language a text is in, by how many of its words are known.
use crate::{Language, Speller, Word};
use std::{cmp::Ordering, ops::Add};

/// How many words of a text there are in each language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    words: usize,
    indonesian: usize,
    english: usize,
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

/// Words that English takes along in names and phrases, and that say more of other languages.
const TAKEN: [&str; 12] = ["da", "de", "del", "der", "en", "est", "et", "la", "le", "les", "van", "von"];

impl Speller {
    /// Names say nothing of the language that a text is in, so only words with a small letter are counted, and the
    /// first of a sentence.
    pub fn fit(&self, words: &[Word]) -> Fit {
        let telling = words.iter().filter(|w| w.first || w.text.starts_with(char::is_lowercase));
        let english = |w: &str| !TAKEN.contains(&w) && self.knows(Language::American, w);
        telling.fold(Fit::default(), |f, w| Fit {
            words: f.words + 1,
            indonesian: f.indonesian + usize::from(self.knows(Language::Indonesian, &w.text)),
            english: f.english + usize::from(english(&w.text)),
        })
    }
}

impl Fit {
    /// The language of a text that says it is in `tagged`.
    pub fn language(self, tagged: Language) -> Speaks {
        if self.words < ENOUGH {
            return Speaks::TooLittle;
        }
        let english = if tagged == Language::Indonesian { Language::American } else { tagged };
        let (own, other, instead) = match tagged {
            Language::Indonesian => (self.indonesian, self.english, english),
            _ => (self.english, self.indonesian, Language::Indonesian),
        };
        if self.words >= ENOUGH_FOR_NONE && own.max(other) * 5 < self.words * 2 {
            return Speaks::Another;
        }
        // Another has to know a good part more to be taken instead.
        if other >= own + 2.max(self.words / 5) { Speaks::This(instead) } else { Speaks::This(tagged) }
    }
}

impl Fit {
    /// The language that knows more of a text which is too short to be sure of, such as a heading.
    pub fn leaning(self, tagged: Language) -> Option<Language> {
        let english = if tagged == Language::Indonesian { Language::American } else { tagged };
        match self.indonesian.cmp(&self.english) {
            Ordering::Greater => Some(Language::Indonesian),
            Ordering::Less => Some(english),
            Ordering::Equal => None,
        }
    }
}

impl Add for Fit {
    type Output = Fit;

    fn add(self, b: Fit) -> Fit {
        Fit {
            words: self.words + b.words,
            indonesian: self.indonesian + b.indonesian,
            english: self.english + b.english,
        }
    }
}
