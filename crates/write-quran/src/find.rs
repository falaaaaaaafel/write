//! Finds verses by where they are, such as `2:255` and `al baqarah 255`, or by their words.
use crate::{PLAIN, Passage, Surah, VERSES, surahs, verses_of};
use std::sync::LazyLock;

/// What stands before a name in the ways that people write it.
const ARTICLES: [&str; 15] =
    ["al", "el", "an", "ar", "as", "ash", "asy", "at", "ath", "ats", "ad", "adh", "adz", "az", "azh"];
/// Words that only say what the others are.
const LABELS: [&str; 13] =
    ["q", "s", "qs", "surah", "surat", "sura", "ayat", "ayah", "verse", "verses", "سوره", "ايه", "الايه"];

/// How others write the sounds of Arabic, and how it is written here. In this order.
const SOUNDS: [(&str, &str); 17] = [
    ("oo", "u"),
    ("ee", "i"),
    ("ou", "u"),
    ("sh", "s"),
    ("sy", "s"),
    ("ts", "s"),
    ("th", "t"),
    ("dh", "d"),
    ("dz", "z"),
    ("zh", "z"),
    ("kh", "h"),
    ("gh", "g"),
    ("o", "a"),
    ("e", "i"),
    ("aw", "au"),
    ("ay", "ai"),
    ("iy", "i"),
];

/// The words of each verse in the ways that they can be asked for, with a space before the first and after the last too.
struct Words {
    /// As in a mushaf, and in the spelling of today.
    spelled: [String; 2],
    /// The same without the letter alif, which many words have in one spelling and not in the other.
    bare: [String; 2],
}

static WORDS: LazyLock<Vec<Words>> = LazyLock::new(|| {
    let each = |(uthmani, plain): (&&str, &str)| {
        let spelled = [uthmani, plain].map(|t| format!(" {} ", folded(t)));
        Words { bare: spelled.each_ref().map(|t| without_alif(t)), spelled }
    };
    VERSES.iter().zip(verses_of(&PLAIN)).map(each).collect()
});

/// The verses that answer to what was typed, the best first. A name alone stands for the first verse of the surah.
pub fn find(asked: &str) -> Vec<Passage> {
    let asked = Asked::read(asked);
    let arabic = asked.words.iter().any(|w| w.chars().any(is_arabic));
    match asked.place(arabic) {
        Some(found) => found,
        None if arabic => {
            let mut found = by_words(&asked);
            // Some verses are alike. A copy can have the number of the one that is meant behind it.
            if let [(n, _)] = asked.numbers[..] {
                found.sort_by_key(|p| u32::from(p.from) != n);
            }
            found
        }
        None => Vec::new(),
    }
}

/// What stands behind a number.
#[derive(Clone, Copy, PartialEq)]
enum Sign {
    /// A colon or the like, as in `2:255`.
    Parts,
    /// A comma or the like, as in `255, 257`.
    Lists,
}

/// What was typed, taken apart.
#[derive(Default)]
struct Asked {
    /// As they were typed, in small letters.
    words: Vec<String>,
    numbers: Vec<(u32, Option<Sign>)>,
}

impl Asked {
    fn read(asked: &str) -> Asked {
        let mut out = Asked::default();
        let (mut in_word, mut in_number) = (false, false);
        for c in asked.chars().flat_map(char::to_lowercase) {
            let digit = match c {
                '0'..='9' => Some(c as u32 - '0' as u32),
                '\u{660}'..='\u{669}' => Some(c as u32 - 0x660),
                '\u{6F0}'..='\u{6F9}' => Some(c as u32 - 0x6F0),
                _ => None,
            };
            let quiet = matches!(c, '\'' | '’' | '‘' | '`' | 'ʿ' | 'ʾ' | 'ʼ' | 'ʻ');
            let letter = c.is_alphabetic() || is_mark(c) || quiet;
            if let Some(d) = digit {
                if !in_number {
                    out.numbers.push((0, None));
                }
                if let Some((n, _)) = out.numbers.last_mut() {
                    *n = n.saturating_mul(10).saturating_add(d);
                }
            } else if letter && in_word {
                out.words.last_mut().expect("a word that was begun").push(c);
            } else if letter && !quiet {
                out.words.push(c.into());
            } else if let Some((_, sign @ None)) = out.numbers.last_mut() {
                *sign = match c {
                    ':' | '/' | '.' => Some(Sign::Parts),
                    ',' | '،' | ';' | '؛' | '&' => Some(Sign::Lists),
                    _ => None,
                };
            }
            in_number = digit.is_some();
            in_word = letter && (in_word || !quiet);
        }
        out
    }

    /// Where the verses are, if that is what was typed. Nothing if the words are to be looked for in the text.
    fn place(&self, arabic: bool) -> Option<Vec<Passage>> {
        let words: Vec<String> = match arabic {
            true => self.words.iter().map(|w| folded(w)).collect(),
            false => self.words.iter().map(|w| w.chars().map(plain).collect()).collect(),
        };
        let words: Vec<&str> = words.iter().map(String::as_str).filter(|w| !LABELS.contains(w)).collect();
        let named = if words.is_empty() { Vec::new() } else { by_name(&words, arabic) };
        let mut numbers = self.numbers.as_slice();
        // The number of the surah stands before a colon, or alone where there is no name.
        let first = numbers.first().filter(|n| words.is_empty() || (n.1 == Some(Sign::Parts) && numbers.len() > 1));
        let surah = first.map(|n| n.0);
        if surah.is_some() {
            numbers = &numbers[1..];
        }
        // A verse can begin with the name of a surah, and one that was copied has a number behind it.
        let far = if numbers.is_empty() { 0 } else { BEGINS - 1 };
        if arabic && surah.is_none() && named.first().is_none_or(|n| n.0 > far) {
            return None;
        }
        let ends: Vec<(u32, u32)> = match numbers {
            [] => vec![(1, 1)],
            [all @ .., _] if all.iter().all(|n| n.1 == Some(Sign::Lists)) => {
                numbers.iter().map(|n| (n.0, n.0)).collect()
            }
            [from, to] => vec![(from.0, to.0)],
            _ => return Some(Vec::new()),
        };
        // All of them, or none if the surah does not have one of them.
        let at = |surah: u32| -> Vec<Passage> {
            let small = |n: u32| u16::try_from(n).ok();
            let each = ends.iter().map(|(from, to)| Passage::new(small(surah)?, small(*from)?, small(*to)?));
            each.collect::<Option<_>>().unwrap_or_default()
        };
        if let Some(surah) = surah {
            return Some(at(surah));
        }
        // With a verse, only the names that are nearest to what was typed.
        let best = named.first().map(|n| n.0);
        let near = named.iter().filter(|n| numbers.is_empty() || Some(n.0) == best);
        let mut found: Vec<Passage> = near.flat_map(|(_, s)| at(u32::from(s.number))).collect();
        if arabic && numbers.is_empty() {
            let more = by_words(self);
            found.extend(more.into_iter().filter(|p| p.from > 1 || !named.iter().any(|n| n.1.number == p.surah)));
        }
        Some(found)
    }
}

/// How far a text is from a name that it only begins with. Nothing that is found is farther.
const BEGINS: u8 = 3;

/// The surahs with a name like this, and how far it is from it.
fn by_name(words: &[&str], arabic: bool) -> Vec<(u8, &'static Surah)> {
    let fold = |words: &[&str]| -> [String; 2] {
        if arabic {
            let whole = words.concat();
            let short = whole.strip_prefix("ال").unwrap_or(&whole).to_string();
            return [whole, short];
        }
        let article = words.len() > 1 && ARTICLES.contains(&words[0]);
        [sounds(&words.concat()), sounds(&words[usize::from(article)..].concat())]
    };
    let asked = fold(words);
    let far = |name: &str| {
        let name = if arabic { folded(name) } else { name.to_lowercase() };
        let parts: Vec<&str> = name.split([' ', '-']).collect();
        let name = fold(&parts);
        let pairs = asked.iter().flat_map(|a| name.iter().map(move |n| (a.as_str(), n.as_str())));
        let long = |s: &str, least: usize| s.chars().count() >= least;
        let of = |(a, n): (&str, &str)| match () {
            _ if a.is_empty() || n.is_empty() => None,
            _ if a == n => Some(0),
            _ if long(a, 2) && n.starts_with(a) => Some(1),
            _ if long(a, 3) && n.contains(a) => Some(2),
            _ if long(n, 4) && a.starts_with(n) => Some(BEGINS),
            _ => None,
        };
        pairs.filter_map(of).min()
    };
    let each = |s: &'static Surah| {
        let names = [s.name, s.arabic].into_iter().chain(s.others.iter().copied());
        let names = names.filter(|n| n.chars().any(is_arabic) == arabic);
        Some((names.filter_map(far).min()?, s))
    };
    let mut found: Vec<_> = surahs().iter().filter_map(each).collect();
    found.sort_by_key(|(far, s)| (*far, s.number));
    found
}

fn by_words(asked: &Asked) -> Vec<Passage> {
    let words: Vec<String> = asked.words.iter().map(|w| folded(w)).filter(|w| !w.is_empty()).collect();
    let spelled = words.join(" ");
    let bare = without_alif(&spelled);
    let enough = |s: &str| s.chars().filter(|&c| c != ' ').count() > 1;
    // Side by side, and then anywhere in the verse. In the same spelling, and then in another one.
    for apart in [false, true] {
        for (words, texts) in [(&spelled, (|w| &w.spelled) as fn(&Words) -> &[String; 2]), (&bare, |w| &w.bare)] {
            if !enough(words) {
                continue;
            }
            let whole = format!(" {words} ");
            let far = |w: &Words| {
                let texts = texts(w);
                if apart {
                    let has = |word: &str| texts.iter().any(|t| t.contains(word));
                    return words.split(' ').all(has).then_some(0);
                }
                let any = |part: &str| texts.iter().any(|t| t.contains(part));
                any(words).then(|| u8::from(!any(&whole)))
            };
            let mut found: Vec<(u8, usize)> =
                WORDS.iter().enumerate().filter_map(|(i, w)| Some((far(w)?, i))).collect();
            if !found.is_empty() {
                found.sort_unstable();
                return found.into_iter().filter_map(|(_, i)| nth(i)).collect();
            }
        }
    }
    Vec::new()
}

/// A verse by how many there are before it.
fn nth(i: usize) -> Option<Passage> {
    let s = surahs().iter().rfind(|s| s.before <= i)?;
    let n = u16::try_from(i - s.before + 1).ok()?;
    Passage::new(s.number, n, n)
}

fn is_arabic(c: char) -> bool {
    ('\u{620}'..='\u{6FF}').contains(&c)
}

/// The signs above and below the letters, those of a mushaf among them, and what only makes a word longer.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6ED}' | '\u{640}' | '\u{200C}' | '\u{200D}')
}

/// Words in Arabic without marks, and with one letter for those that are often written for each other.
fn folded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().filter(|&c| !is_mark(c)) {
        match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ى' | 'ئ' | 'ی' | 'ې' => out.push('ي'),
            'ؤ' => out.push('و'),
            'ة' | 'ہ' | 'ھ' | 'ە' | 'ۃ' => out.push('ه'),
            'ک' | 'ڪ' => out.push('ك'),
            'ء' => {}
            c => out.push(c),
        }
    }
    out
}

fn without_alif(text: &str) -> String {
    text.replace('ا', "")
}

/// A letter without the sign that it has where Arabic is written in Latin script.
fn plain(c: char) -> char {
    match c {
        'ā' | 'â' | 'á' => 'a',
        'ī' | 'î' | 'í' => 'i',
        'ū' | 'û' | 'ú' => 'u',
        'ḥ' | 'ḫ' => 'h',
        'ṣ' | 'š' | 'ṡ' => 's',
        'ḍ' | 'ḏ' => 'd',
        'ṭ' | 'ṯ' => 't',
        'ẓ' | 'ż' => 'z',
        'ġ' => 'g',
        'ǧ' => 'j',
        c => c,
    }
}

/// A name in Latin letters as it sounds, so that its spellings are one.
fn sounds(name: &str) -> String {
    let plain = |c: char| if c == 'q' { 'k' } else { plain(c) };
    let mut out: String = name.chars().map(plain).filter(char::is_ascii_lowercase).collect();
    for (from, to) in SOUNDS {
        out = out.replace(from, to);
    }
    if out.ends_with("ah") {
        out.pop();
    }
    let mut last = None;
    out.retain(|c| last.replace(c) != Some(c));
    out
}
