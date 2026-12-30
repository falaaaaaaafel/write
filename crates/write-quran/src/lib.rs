//! The text of the Qur'an of the Tanzil Project (<https://tanzil.net>), and how a verse is found in it. See
//! `data/README.md` for its terms. The text is never changed: what this gives are pieces of it as they came.
mod find;
mod names;

pub use find::find;

use std::{io::Read, sync::LazyLock};

/// The words that have to stand near the text, and where it can be found.
pub const SOURCE: (&str, &str) = ("Tanzil Project", "https://tanzil.net");

/// How many words the line above a surah has.
const BISMILLAH: usize = 4;

static UTHMANI: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!("../data/uthmani.txt.br")));
static PLAIN: LazyLock<String> = LazyLock::new(|| unpack(include_bytes!("../data/simple-clean.txt.br")));
static VERSES: LazyLock<Vec<&'static str>> = LazyLock::new(|| verses_of(&UTHMANI));

static SURAHS: LazyLock<Vec<Surah>> = LazyLock::new(|| {
    let mut before = 0;
    let of =
        |(i, &(name, arabic, verses, others)): (usize, &(&'static str, &'static str, u16, &'static [&'static str]))| {
            let s = Surah { number: i as u16 + 1, name, arabic, verses, others, before };
            before += usize::from(verses);
            s
        };
    names::NAMES.iter().enumerate().map(of).collect()
});

fn unpack(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut from = brotli_decompressor::Decompressor::new(bytes, 64 << 10);
    from.read_to_string(&mut out).expect("a text that was packed whole");
    out
}

/// The verses of a text, without the line that stands above a surah. The text has it at the start of the first verse.
fn verses_of(text: &'static str) -> Vec<&'static str> {
    let mut all: Vec<&str> = text.lines().collect();
    for s in surahs().iter().filter(|s| bismillah(s.number).is_some()) {
        let words = all[s.before].splitn(BISMILLAH + 1, ' ');
        all[s.before] = words.last().unwrap_or("");
    }
    all
}

/// One of the 114 parts of the Qur'an.
#[derive(Debug, PartialEq, Eq)]
pub struct Surah {
    pub number: u16,
    pub name: &'static str,
    pub arabic: &'static str,
    /// How many it has.
    pub verses: u16,
    others: &'static [&'static str],
    /// How many verses the surahs before it have.
    before: usize,
}

/// All of them, in order.
pub fn surahs() -> &'static [Surah] {
    &SURAHS
}

pub fn surah(number: u16) -> Option<&'static Surah> {
    surahs().get(usize::from(number).checked_sub(1)?)
}

/// The whole text as it came, a verse in each line.
pub fn uthmani() -> &'static str {
    &UTHMANI
}

/// The text of a verse. That of the first one is without the line above the surah.
pub fn verse(number: u16, verse: u16) -> Option<&'static str> {
    let s = surah(number).filter(|s| (1..=s.verses).contains(&verse))?;
    Some(VERSES[s.before + usize::from(verse) - 1])
}

/// The line that stands above a surah, where it is not a verse itself.
pub fn bismillah(number: u16) -> Option<&'static str> {
    // The first surah begins with it as a verse, and the ninth has none.
    surah(number).filter(|s| s.number != 1 && s.number != 9).and_then(|_| UTHMANI.lines().next())
}

/// A number with the digits that a mushaf has.
pub fn digits(n: u16) -> String {
    n.to_string().chars().filter_map(|c| char::from_u32('\u{660}' as u32 + c.to_digit(10)?)).collect()
}

/// Verses of a surah that follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passage {
    pub surah: u16,
    pub from: u16,
    pub to: u16,
}

impl Passage {
    /// Nothing if the surah does not have them.
    pub fn new(number: u16, from: u16, to: u16) -> Option<Passage> {
        let last = surah(number)?.verses;
        (1 <= from && from <= to && to <= last).then_some(Passage { surah: number, from, to })
    }

    /// Each verse with its number.
    pub fn verses(self) -> impl Iterator<Item = (u16, &'static str)> {
        (self.from..=self.to).filter_map(move |n| Some((n, verse(self.surah, n)?)))
    }

    /// The number of the verse, or those of the first and the last, such as `255–257`.
    pub fn numbers(self) -> String {
        self.numbers_in(|n| n.to_string())
    }

    fn numbers_in(self, write: impl Fn(u16) -> String) -> String {
        let to = if self.to > self.from { format!("–{}", write(self.to)) } else { String::new() };
        write(self.from) + &to
    }

    /// How a text in Indonesian says where the verses are from, such as `QS. Al-Baqarah [2]: 255`.
    pub fn reference(&self) -> String {
        let name = surah(self.surah).map_or("", |s| s.name);
        format!("QS. {name} [{}]: {}", self.surah, self.numbers())
    }

    /// How a text in Arabic says it, such as `البقرة: ٢٥٥`.
    pub fn reference_in_arabic(&self) -> String {
        let name = surah(self.surah).map_or("", |s| s.arabic);
        format!("{name}: {}", self.numbers_in(digits))
    }
}
